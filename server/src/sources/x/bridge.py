"""Overlord's bridge to twscrape, which makes every request to X.

Built into the server and run by its embedded Python (server/src/python.rs);
`TwscrapeApi` in server/src/sources/x/mod.rs is the only caller. Each function
takes one JSON string and returns one. The bridge maps nothing: tweets go back
as twscrape's own models, and Rust turns them into posts; trends go back as X's
own objects (twscrape's `Trend` model drops a story's picture and context), and
Rust turns them into list items. What twscrape's models leave out of a post
(a poll's pictures, a broadcast, X's translation of its text, the assets its
cashtags name, what it discloses, who is tagged in its media) goes back beside
the posts as X gives it, by post id, and what they leave out of an account (the organization it belongs to) by user id.
"""

import asyncio
import contextlib
import json
import os
import time
from datetime import datetime, timezone

# twscrape reports usage to PostHog unless told not to.
os.environ.setdefault("TWS_TELEMETRY", "0")

ACCOUNT = "overlord"
TRENDS_QUEUE = "GenericTimelineById"
PLACE_QUEUE = "TrendsPlace"
PLACE_URL = "https://x.com/i/api/1.1/trends/place.json"
# The Explore page's "For you" tab, which twscrape does not name: its timeline
# id is the same encoding as the others' (see `trends_raw`), of "for_you".
FOR_YOU = "VGltZWxpbmU6DAC2CwABAAAAB2Zvcl95b3UAAA=="
# The home timeline's operations, which twscrape does not have. Their ids come
# from X's web client (its `bundle.HomeTimeline` chunk), as twscrape's own do:
# `HomeLatestTimeline` is the Following tab (newest first, or ranked by X with
# `enableRanking`), `HomeTimeline` the For You tab.
OP_HOME_LATEST = "OU8f68yfaJlbpTNIeZc33Q/HomeLatestTimeline"
OP_HOME_FOR_YOU = "x_pyAlrvLS_gpSMHQGEoLQ/HomeTimeline"
# Ask for the formatted text of X Articles (long-form posts), which twscrape's
# `search_raw` turns off: without it a post's article has only a plain preview.
ARTICLE_TOGGLES = {"withArticleRichContentState": True, "withArticlePlainText": False}
# Search results name the person a post replies to without their profile
# (picture included); unless they wrote one of the posts read, a search asks X
# for at most this many of them, one request each, and the next poll goes on.
MAX_PROFILE_LOOKUPS = 20
# Profiles seen on pages or asked for, by user id, are kept this long and at
# most this many, so a person replied to again costs no request.
PROFILE_TTL = 24 * 60 * 60
MAX_PROFILES = 5000
# X sends the post a post quotes, but of the post that one quotes in turn only
# the id; unless a page read holds it, a search asks X for at most this many
# of them, one request each, and the next poll goes on.
MAX_QUOTE_LOOKUPS = 10
# Posts asked for so are kept this long and at most this many, so one that a
# later poll meets again costs no request.
QUOTE_TTL = 24 * 60 * 60
MAX_QUOTES = 2000
# Most choices twscrape reads off a poll's card.
MAX_POLL_CHOICES = 20
# Where X puts its own translation of a post's text, beside the post's
# `rest_id`: `{"is_available": ..., "data": {...}}`. twscrape asks for it (the
# feature `responsive_web_grok_show_grok_translated_post`) into the language
# it reads X in (its `x-twitter-client-language`, `en`), and drops it.
TRANSLATION = "grok_translated_post_with_availability"
# What is passed on of a translation's `data`: the text, the language X took
# the post to be in and the one it translated into, and the links it marks.
TRANSLATION_KEYS = ("translation", "source_language", "destination_language", "entities")
# Where X makes the translation it did not send with a post, which its own
# client asks for as it shows the post: the queue is Overlord's name for it.
# Once asked for, X sends it with the post on every later read. X allows 100 of
# these in 15 minutes.
TRANSLATE_QUEUE = "GrokTranslation"
TRANSLATE_URL = "https://api.x.com/2/grok/translation.json"
# The most asked for in one call (each a request, all at once), and how
# long each may take, in seconds.
MAX_TRANSLATIONS = 10
# X writes a translation as it is read: a long post's took 23 s.
TRANSLATE_TIMEOUT = 40
# What came of asking is kept this long, so that a post X does not translate is
# not asked about with every poll that reads it.
TRANSLATED_TTL = 60 * 60
MAX_TRANSLATED = 2000
# Where X puts the label it shows beside an account's name, beside the user's
# `rest_id`: `{"label": {...}}`, or `{}` for an account without one. An
# account that belongs to a verified organization is labelled with it.
# twscrape's `User` drops it.
AFFILIATION = "affiliates_highlighted_label"
# What is passed on of a label: what it is for (`BusinessLabel` for an
# organization), the organization's name, its picture (`{"url": ...}`) and the
# link to its account (`{"url": "https://twitter.com/<handle>", ...}`).
AFFILIATION_KEYS = ("userLabelType", "description", "badge", "url")
# Where X puts what is disclosed about a post, beside the post's `rest_id`:
# `{"ai_generated_disclosure": {"has_ai_generated_media": true, ...},
# "advertising_disclosure": {"is_paid_promotion": true}}`, each only where it
# holds. It is empty unless the request turns these features on, which
# twscrape's do not; its `Tweet` drops it.
DISCLOSURE = "content_disclosure"
DISCLOSURE_FEATURES = {
    "content_disclosure_indicator_enabled": True,
    "content_disclosure_ai_generated_indicator_enabled": True,
}
# The cards of what plays: X's video broadcasts (the older Periscope card
# among them) and Spaces, its audio rooms. A card's name ends with its kind.
PLAYING_CARDS = {"broadcast": "broadcast", "periscope_broadcast": "broadcast", "audiospace": "space"}
# X's record of broadcasts: their state, times, viewers and media key. twscrape
# has no operation for it, so it is asked through its `QueueClient`, as a
# place's trends are; one request takes this many ids.
SHOW_QUEUE = "BroadcastShow"
SHOW_URL = "https://x.com/i/api/1.1/broadcasts/show.json"
SHOW_BATCH = 100
# What Overlord reads of a broadcast's record.
SHOW_KEYS = (
    "state",
    "status",
    "media_key",
    "available_for_replay",
    "start_ms",
    "end_ms",
    "scheduled_start_ms",
    "total_watching",
    "total_watched",
    "width",
    "height",
    "twitter_user_id",
)
# A Space's card holds its id and nothing else. The operation that tells the
# rest (and, unlike the newer one of the same name, its media key) comes from
# X's web client, as the home timeline's do, with the variables it sends.
OP_SPACE = "HPEisOmj1epUNLCWTYhUWw/AudioSpaceById"
SPACE_VARIABLES = {
    "isMetatagsQuery": True,
    "withReplays": True,
    "withListeners": True,
    "withDownvotePerspective": False,
    "withReactionsMetadata": False,
    "withReactionsPerspective": False,
    "withSuperFollowsUserFields": True,
    "withSuperFollowsTweetFields": True,
    "withBirdwatchPivots": False,
    "withScheduledSpaces": True,
}
# What Overlord reads of a Space's metadata.
SPACE_KEYS = (
    "state",
    "title",
    "media_key",
    "is_space_available_for_replay",
    "started_at",
    "ended_at",
    "scheduled_start",
    "total_live_listeners",
    "total_replay_watched",
)
# Spaces are asked for one request each, at most this many a call; the next
# poll goes on. One that has ended is kept for a day, since nothing of it
# changes; any other for a minute, so that its end is noticed.
MAX_SPACE_LOOKUPS = 10
SPACE_TTL = 60
ENDED_SPACE_TTL = 24 * 60 * 60
MAX_SPACES = 1000
# Where a broadcast or a Space plays from, by its media key.
STREAM_QUEUE = "LiveVideoStream"
STREAM_URL = "https://x.com/i/api/1.1/live_video_stream/status/"
STREAM_PARAMS = {"client": "web", "use_syndication_guest_id": "false", "cookie_set_host": "x.com"}
# The most assets passed on of one post's cashtags: Overlord shows the first.
MAX_STOCKS = 4
# What X's card for a cashtag asks, which tells the asset's price and the
# day's prices. twscrape has no operation for it: the id comes from X's web
# client (its `smartTagAttachmentCardQuery`), as the home timeline's do, with
# the variables it sends (a day, in steps of five minutes).
OP_STOCK = "9TIRBdXgl0dKVtaZtaCXqg/smartTagAttachmentCardQuery"
STOCK_VARIABLES = {"timeframe": "1D", "candleSize": "5m"}
# The longest ticker symbol asked about.
MAX_SYMBOL = 12
# X's operation for an account by its handle, which names its queue: not the
# one the reads of posts look profiles up on (`UserByRestId`).
PROFILE_QUEUE = "UserByScreenName"
# The longest handle asked about.
MAX_HANDLE = 15
# X's operation for a post by its id (`tweet_details_raw`), which names its
# queue: the posts that quoted posts quote are asked for on it, too.
POST_QUEUE = "TweetDetail"
# X's operation for many posts by their ids (`tweets_by_ids_raw`), which names
# its queue: X allows 500 of these in 15 minutes, and nothing else asks it.
STANDING_QUEUE = "TweetResultsByRestIds"
# The most posts one request asks about.
MAX_STANDING = 100
# X's hashflags (the pictures its client shows after some hashtags while a
# campaign runs, and the animations some campaigns give their posts' likes),
# which it sends with no post: the list its web client reads.
# twscrape has no operation for it; the queue is Overlord's name for it.
HASHFLAGS_QUEUE = "Hashflags"
HASHFLAGS_URL = "https://x.com/i/api/1.1/hashflags.json"
# The most digits of a post's id: a 64-bit number.
MAX_ID_DIGITS = 20

_api = None
# One request at a time: a second one would find the account busy.
_lock = None
# User id -> (monotonic time stored, `User.dict()` with the account's label
# (`_labelled`) where a page told it, or None for an account X would not show),
# oldest first.
_profiles = {}
# Post id -> (monotonic time stored, a post asked for by its id as `_look_up`
# gives it, or None for one X would not show or twscrape could not read),
# oldest first.
_quotes = {}
# Post id -> (monotonic time stored, X's translation of it as `_translations`
# gives one, or None where asking for it gave none), oldest first.
_translated = {}
# Space id -> (monotonic time stored, `(info, host)` as `_space` gives them,
# or None for one X would not show), oldest first.
_spaces = {}
# Queue -> X's rate limit on it, as the last response that told it did:
# `{"limit", "remaining", "reset"}` (requests a window allows, requests left
# in this one, and when it ends in seconds since the Unix epoch).
_budgets = {}


async def init(args: str) -> str:
    """Opens the accounts database `db` and stores the session `cookies` in it."""
    global _api, _lock
    try:
        from twscrape import API
        from twscrape.api import GQL_FEATURES
    except ImportError as err:
        raise RuntimeError(
            f"twscrape is not installed for the embedded Python ({err}); "
            "see OVERLORD_PYTHON_PATH in AGENTS.md"
        ) from err

    options = json.loads(args)
    # twscrape sends these with every operation it asks; for the posts it asks
    # for one by one (`tweet_details_raw`) there is no other way to add any.
    GQL_FEATURES.update(DISCLOSURE_FEATURES)
    _watch_budgets()
    # A busy account is waited for briefly; a rate-limited one raises NoAccountError.
    api = API(options["db"], raise_when_no_account=True, wait_timeout=10, wait_interval=1)
    await api.pool.add_account_cookies(ACCOUNT, options["cookies"])
    _api, _lock = api, asyncio.Lock()
    return "{}"


def _watch_budgets():
    """Has every response twscrape gets tell its queue's rate limit
    (`_note_budget`), by wrapping `QueueClient.get`, which all of its requests
    go through. The pages a read yields would not do: twscrape passes on no
    response without posts (a search that finds nothing costs two or three
    requests that way), and it reads the headers itself only to lock a queue
    once nothing is left."""
    from twscrape.queue_client import QueueClient

    get = QueueClient.get
    if getattr(get, "watched", False):
        return

    async def watched(self, url, params=None):
        reply = await get(self, url, params=params)
        _note_budget(self.queue, reply)
        return reply

    watched.watched = True
    QueueClient.get = watched


def _note_budget(queue: str, reply):
    """Keeps the rate limit X sends with `reply` (its `x-rate-limit-*`
    headers) as `queue`'s budget. A response without them leaves the budget as
    it was."""
    headers = getattr(reply, "headers", None)
    try:
        _budgets[queue] = {
            name: int(headers[f"x-rate-limit-{name}"]) for name in ("limit", "remaining", "reset")
        }
    except (KeyError, TypeError, ValueError):
        pass


async def search(args: str) -> str:
    """Searches X for `query` (`product`: Latest or Top), newest pages first.

    Reads at most `max_pages` pages, and stops after the page that reaches
    `since_id` (a post already seen), so a poll costs one request when little
    is new. Returns `{"status": "ok", "tweets": [...]}`, or the reason no
    account could search: `rate_limited` (with `retry_after` seconds) or
    `unauthorized`. `users` holds, by id, the profiles of the people the posts
    reply to that are known (see `_reply_profiles`); `quotes`, by id, the
    posts that quoted posts quote in turn and X left out (see
    `_nested_quotes`); `polls`, by post id, what twscrape leaves out of the
    posts' polls, their choices' pictures and their end (see `_poll`);
    `broadcasts`, by post id, the broadcasts and Spaces the posts' cards are
    for, with what X tells of each (see `_playing`); `translations`, by post
    id, X's own translations of the posts' texts, where X sent one (see
    `_translations`); `untranslated`, by post id, the language of those X can
    translate and sent none with (see `translate`); `stocks`, by post id, the assets the posts' cashtags
    name, where X knows them (see `_stocks`); `affiliations`, by user id, the
    labels X shows beside the names of the posts' authors, where an account
    has one (see `_affiliations`); `disclosures`, by post id, what X says is
    disclosed about the posts, such as media made with AI (see
    `_disclosures`); `tagged`, by post id, the accounts tagged in the posts'
    pictures and videos (see `_tagged`); `listed`, the ids of the posts that
    are entries of their own in the timeline (see `_listed`);
    `budget`, X's rate limit on searches as its last response told it (see
    `_budgets`; null before X has told one), by which Overlord paces the
    feeds that refresh as often as X allows.
    """
    from twscrape.api import OP_SearchTimeline

    options = json.loads(args)
    # `search_raw` (twscrape 0.22.0) with ARTICLE_TOGGLES: the same request.
    variables = {
        "rawQuery": options["query"],
        "count": 20,
        "product": options["product"],
        "querySource": "typed_query",
    }
    return await _read_posts(OP_SearchTimeline, variables, options)


async def home(args: str) -> str:
    """The account's home timeline, as X's web client asks for it: `timeline`
    is `following` (the accounts it follows, newest first), `popular` (the
    same posts, ranked by X) or `for_you` (X's picks). Without ads.

    Pages, `max_pages`, `since_id` and the reply are as for `search`.
    """
    options = json.loads(args)
    timeline = options["timeline"]
    if timeline == "for_you":
        op = OP_HOME_FOR_YOU
        variables = {
            "count": 20,
            "includePromotedContent": False,
            "requestContext": "launch",
            "withCommunity": True,
        }
    else:
        op = OP_HOME_LATEST
        variables = {
            "count": 20,
            "enableRanking": timeline == "popular",
            "includePromotedContent": False,
            "requestContext": "launch",
        }
    return await _read_posts(op, variables, options)


async def _read_posts(op: str, variables: dict, options: dict) -> str:
    """Reads the timeline of posts `op` asks for with `variables`, page by
    page, up to `max_pages` or the page that reaches `since_id` (see
    `search`), and returns the reply `search` describes."""
    from twscrape import NoAccountError
    from twscrape.models import parse_tweets

    since_id = options.get("since_id")
    tweets, polls, playing, translations, stocks = {}, {}, {}, {}, {}
    affiliations, disclosures, tagged, untranslated = {}, {}, {}, {}
    listed = []
    # twscrape names an operation's queue after it.
    queue = op.split("/")[-1]
    async with _lock:
        try:
            pages = _api._gql_items(op, variables, toggles=ARTICLE_TOGGLES)
            async with contextlib.aclosing(pages) as pages:
                count = 0
                async for page in pages:
                    count += 1
                    known, new = False, 0
                    raw = page.json()
                    ads = _promoted_ids(raw)
                    listed.extend(_listed(raw))
                    for post, card in _cards(raw):
                        poll, plays = _poll(card), _plays(card)
                        if poll:
                            polls[post] = poll
                        if plays:
                            playing[post] = plays
                    translations.update(_translations(raw))
                    untranslated.update(_untranslated(raw))
                    stocks.update(_stocks(raw))
                    labels = _affiliations(raw)
                    affiliations.update(labels)
                    disclosures.update(_disclosures(raw))
                    tagged.update(_tagged(raw))
                    for tweet in parse_tweets(page):
                        if tweet.id in ads:
                            continue
                        _remember_authors(tweet, labels)
                        if tweet.id not in tweets:
                            tweets[tweet.id] = tweet
                            new += 1
                        if since_id is not None and tweet.id <= since_id:
                            known = True
                    if known or new == 0 or count >= options["max_pages"]:
                        break
        except NoAccountError:
            # Pages read before the limit was hit are still worth showing.
            if not tweets:
                return json.dumps(await _unavailable(queue))
            # twscrape drops the response that says nothing is left.
            if queue in _budgets:
                _budgets[queue]["remaining"] = 0
        await _playing(playing)
        owners = [entry["owner"] for entry in playing.values() if entry.get("owner")]
        users = await _reply_profiles(tweets.values(), owners)
        quotes = await _nested_quotes(
            tweets, translations, untranslated, affiliations, disclosures, tagged
        )
        for id in list(untranslated):
            entry = _asked_translation(id)
            if entry:
                del untranslated[id]
                if entry[1]:
                    translations[id] = entry[1]

    for entry in playing.values():
        owner = entry.pop("owner", None)
        if owner:
            entry["user"] = users.get(owner)
    found = [tweet.dict() for tweet in tweets.values()]
    reply = {
        "status": "ok",
        "tweets": found,
        "users": users,
        "quotes": quotes,
        "polls": polls,
        "broadcasts": playing,
        "translations": translations,
        "untranslated": untranslated,
        "stocks": stocks,
        "affiliations": affiliations,
        "disclosures": disclosures,
        "tagged": tagged,
        "listed": listed,
        "budget": _budgets.get(queue),
    }
    return json.dumps(reply, default=_json_default)


async def states(args: str) -> str:
    """How broadcasts and Spaces stand now, for posts stored while they had
    not ended, or before X had told of them: `{"status": "ok", "broadcasts":
    {id: info}, "spaces": {id: info}, "hosts": {id: user}}`, the `info` of
    `_playing` for the ids asked in `broadcasts` and `spaces`, and whose each
    Space is. One X does not tell of is left out; the Spaces are asked for
    in the order given, at most `MAX_SPACE_LOOKUPS`. Nothing here fails: what
    cannot be asked now is asked again by a later poll."""
    options = json.loads(args)
    spaces, hosts = {}, {}
    async with _lock:
        broadcasts = await _show(_ids(options.get("broadcasts")))
        budget = [MAX_SPACE_LOOKUPS]
        for id in _ids(options.get("spaces")):
            found = await _space(id, budget)
            if found:
                spaces[id] = found[0]
                if found[1]:
                    hosts[id] = found[1]
    reply = {"status": "ok", "broadcasts": broadcasts, "spaces": spaces, "hosts": hosts}
    return json.dumps(reply)


async def stream(args: str) -> str:
    """Where the broadcast or Space with `media_key` plays from now: `{"status":
    "ok", "url": ...}`, an HLS playlist (a live one's while it runs, its
    replay's after), or null when X has nothing to play (not started, ended
    without a replay, gone: X answers 404, which twscrape gives up on). Or
    `rate_limited` or `unauthorized`, as `search` does."""
    from twscrape import NoAccountError
    from twscrape.queue_client import QueueClient

    key = json.loads(args)["media_key"]
    url = None
    if isinstance(key, str) and key and all(c.isdigit() or c == "_" for c in key):
        async with _lock:
            try:
                queue = QueueClient(_api.pool, STREAM_QUEUE, _api.debug, proxy=_api.proxy)
                async with queue as client:
                    reply = await client.get(STREAM_URL + key, params=STREAM_PARAMS)
                source = reply.json().get("source") if reply is not None else None
                url = source.get("location") if isinstance(source, dict) else None
            except NoAccountError:
                return json.dumps(await _unavailable(STREAM_QUEUE))
            except Exception:
                url = None
    return json.dumps({"status": "ok", "url": url if isinstance(url, str) else None})


async def stock(args: str) -> str:
    """What the asset with the ticker `symbol` trades at, as X's card for a
    cashtag shows it: `{"status": "ok", "stock": {"quote": ..., "logo": ...,
    "points": [...]}}`, X's `quote` of the asset (its `price` and
    `change_24h_percent`), the address of its logo (`logo_url`: no ticker
    tells it, a currency's is not where a share's is) and the day's prices
    (of each of X's `data_points`, its `timestamp` and `price`), all as X
    gives them; `stock` is null for a symbol X knows no asset by. With the `budget` of the queue, or `rate_limited` or
    `unauthorized`, as `search` does. One request, on a queue of its own.
    The symbol must be letters, digits, `.` and `_`."""
    from twscrape import NoAccountError

    symbol = json.loads(args)["symbol"]
    queue = OP_STOCK.split("/")[-1]
    found = None
    plain = isinstance(symbol, str) and symbol.isascii() and 0 < len(symbol) <= MAX_SYMBOL
    if plain and all(c.isalnum() or c in "._" for c in symbol):
        async with _lock:
            try:
                reply = await _api._gql_item(OP_STOCK, {"assetSymbol": symbol, **STOCK_VARIABLES})
            except NoAccountError:
                return json.dumps(await _unavailable(queue))
        data = reply.json().get("data") if reply is not None else None
        found = _quote(data if isinstance(data, dict) else {})
    return json.dumps({"status": "ok", "stock": found, "budget": _budgets.get(queue)})


def _quote(data: dict):
    """What `data` (X's reply to `OP_STOCK`) tells of an asset, or None when
    it tells of none: X answers for a symbol it knows no asset by without
    `finance_asset_data`."""
    part = lambda held, name: held.get(name) if isinstance(held.get(name), dict) else {}
    asset = part(part(data, "finance_asset_data"), "asset")
    if not asset:
        return None
    points = part(data, "finance_chart_data").get("data_points")
    return {
        "quote": asset.get("quote"),
        "logo": asset.get("logo_url"),
        "points": [
            {"timestamp": point.get("timestamp"), "price": point.get("price")}
            for point in (points if isinstance(points, list) else [])
            if isinstance(point, dict)
        ],
    }


async def known_profile(args: str) -> str:
    """The account with `handle` as a page read (or a lookup) within
    `PROFILE_TTL` told of it: `{"status": "ok", "profile": ...}`, null when
    none did. Asks X nothing and waits for nobody."""
    profile = _known(json.loads(args)["handle"])
    return json.dumps({"status": "ok", "profile": profile}, default=_json_default)


async def profile(args: str) -> str:
    """The account with `handle`: `{"status": "ok", "profile": ...}`,
    twscrape's `User.dict()` with the account's label (`_labelled`), or null
    when X shows no such account (nobody's handle, or a suspended one). With
    the `budget` of the queue, or `rate_limited` or `unauthorized`, as
    `search` does. One request, on a queue of its own, unless a page read
    while this waited told of the account. The handle must be letters, digits
    and `_`."""
    from twscrape import NoAccountError
    from twscrape.models import parse_user

    handle = json.loads(args)["handle"]
    found = None
    plain = isinstance(handle, str) and handle.isascii() and 0 < len(handle) <= MAX_HANDLE
    if plain and all(c.isalnum() or c == "_" for c in handle):
        async with _lock:
            found = _known(handle)
            if found is None:
                try:
                    reply = await _api.user_by_login_raw(handle)
                except NoAccountError:
                    return json.dumps(await _unavailable(PROFILE_QUEUE))
                user = parse_user(reply) if reply is not None else None
                if user:
                    found = _labelled(user, _affiliations(reply.json()))
                    _remember(user.id_str, found)
    reply = {"status": "ok", "profile": found, "budget": _budgets.get(PROFILE_QUEUE)}
    return json.dumps(reply, default=_json_default)


def _known(handle: str):
    """The profile kept of the account with `handle`, in any case, or None.
    The newest first: a handle can pass from one account to another."""
    wanted = handle.lower()
    for stored, profile in reversed(_profiles.values()):
        if profile and profile["username"].lower() == wanted:
            return profile if time.monotonic() - stored <= PROFILE_TTL else None
    return None


async def post(args: str) -> str:
    """The post `id`, in a reply like `search`'s: `tweets` holds it alone, as
    `_bare` gives it, or nothing when X shows no such post (deleted, or by an
    account that is protected, suspended or gone). Beside it are X's
    `translations`, its author's label (`affiliations`) and what twscrape
    leaves out of its poll (`polls`). One request, unless it was asked for
    lately, here or for the post around it (`_nested_quotes`), and one more
    for a translation X can make and did not send, with `translate`. One remembered
    as not to be had is asked for again: what failed then may have been the
    request. The id must be digits."""
    from twscrape import NoAccountError

    options = json.loads(args)
    id = options["id"]
    kept = None
    plain = isinstance(id, str) and id.isascii() and id.isdigit()
    if plain and len(id) <= MAX_ID_DIGITS:
        async with _lock:
            entry = _quotes.get(id)
            if entry is None or entry[1] is None or time.monotonic() - entry[0] > QUOTE_TTL:
                try:
                    entry = await _look_up(id)
                except NoAccountError:
                    return json.dumps(await _unavailable(POST_QUEUE))
            kept = entry[1]
            if kept and options.get("translate") and kept["untranslated"] is not None:
                told, _ = await _translate([{"id": id, "language": kept["untranslated"]}], 0)
                if told:
                    kept["translation"], kept["untranslated"] = told[id], None
    reply = {"status": "ok", "tweets": [], "budget": _budgets.get(POST_QUEUE)}
    if kept:
        reply["tweets"].append(kept["post"])
        reply["translations"] = {id: kept["translation"]} if kept["translation"] else {}
        reply["affiliations"] = {kept["author"]: kept["label"]} if kept["label"] else {}
        reply["polls"] = {id: kept["poll"]} if kept["poll"] else {}
    return json.dumps(reply, default=_json_default)


async def standing(args: str) -> str:
    """Whether X still has the posts `ids`: `{"status": "ok", "standing": {id:
    bool}}`, false for one that was deleted. One request, for the first
    `MAX_STANDING` of them. X answers for each in turn, with nothing for a post
    it does not have. A post it does not say this of is left out: one it holds back
    for another reason (its author's account is protected, say), one asked for
    in a reply that came with errors, which may be why nothing is there, and
    all of them while X's rate limit lasts."""
    from twscrape import NoAccountError

    ids = []
    for id in json.loads(args)["ids"]:
        plain = isinstance(id, str) and id.isascii() and id.isdigit()
        if plain and len(id) <= MAX_ID_DIGITS and id not in ids:
            ids.append(id)
    ids = ids[:MAX_STANDING]
    found = {}
    if ids:
        async with _lock:
            try:
                reply = await _api.tweets_by_ids_raw([int(id) for id in ids])
            except NoAccountError:
                reply = None
        raw = reply.json() if reply is not None else {}
        results = _at(raw, "data", "tweetResult")
        if isinstance(results, list) and len(results) == len(ids):
            for id, entry in zip(ids, results):
                if entry == {}:
                    if not raw.get("errors"):
                        found[id] = False
                elif _at(entry, "result", "__typename") in ("Tweet", "TweetWithVisibilityResults"):
                    found[id] = True
    return json.dumps({"status": "ok", "standing": found})


async def hashflags(args: str) -> str:
    """X's hashflags that show now: `{"hashflags": [...]}`, each as X gives it
    (a `hashtag`, its `asset_url`, its `animations`, and when its campaign
    starts and ends). One request. An answer that is no list is an error, of
    this alone: it does not go through twscrape's `QueueClient.get`, which
    would take the account out of use for a refusal."""
    from twscrape.queue_client import QueueClient

    async with _lock:
        queue = QueueClient(_api.pool, HASHFLAGS_QUEUE, _api.debug, proxy=_api.proxy)
        async with queue as client:
            reply = await client.ctx.clt.request("GET", HASHFLAGS_URL)
    if reply.status_code != 200:
        raise RuntimeError(f"X answered {reply.status_code}")
    found = reply.json()
    if not isinstance(found, list):
        raise RuntimeError("X answered with no list")
    return json.dumps({"hashflags": found})


async def trends(args: str) -> str:
    """X's trends, in X's order: with a `place` (a WOEID), that place's top
    trends (`1.1/trends/place.json`, not tailored to the account); else the
    Explore tab `category` (`for_you`, `trending`, `news`, `sport` or
    `entertainment`), one page, which holds the whole list.

    Returns `{"status": "ok", "trends": [...]}` (X's own objects: a tab's
    `TimelineTrend`s as twscrape reads them off the page, a place's trends as
    the endpoint gives them) with the `budget` of the queue asked, or
    `rate_limited` or `unauthorized`, as `search` does.
    """
    from twscrape import NoAccountError

    options = json.loads(args)
    place = options.get("place")
    queue = PLACE_QUEUE if place else TRENDS_QUEUE
    async with _lock:
        try:
            found = await (_place_trends(place) if place else _tab_trends(options["category"]))
        except NoAccountError:
            return json.dumps(await _unavailable(queue))

    reply = {"status": "ok", "trends": found, "budget": _budgets.get(queue)}
    return json.dumps(reply, default=_json_default)


async def _tab_trends(category: str) -> list:
    from twscrape.utils import to_old_rep

    pages = _api.trends_raw(FOR_YOU if category == "for_you" else category)
    async with contextlib.aclosing(pages) as pages:
        async for page in pages:
            return list(to_old_rep(page.json())["trends"].values())
    return []


async def _place_trends(place: int) -> list:
    from twscrape.queue_client import QueueClient

    async with QueueClient(_api.pool, PLACE_QUEUE, _api.debug, proxy=_api.proxy) as client:
        reply = await client.get(PLACE_URL, params={"id": str(place)})
    if reply is None:
        return []
    # One entry per place asked for.
    found = reply.json()
    return found[0].get("trends") or [] if found else []


def _promoted_ids(raw) -> set:
    """The ids of the ads on a page (`raw`, as X sent it): X puts them in the
    home timeline even when asked for none (`includePromotedContent`), as
    entries whose content has `promotedMetadata`. Being old posts, they would
    also stop the reading at `since_id` early."""
    found, stack = set(), [raw]
    while stack:
        node = stack.pop()
        if isinstance(node, dict):
            if "promotedMetadata" in node:
                result = (node.get("tweet_results") or {}).get("result") or {}
                # A post with visibility results wraps the post.
                result = result.get("tweet") or result
                rest_id = str(result.get("rest_id", ""))
                if rest_id.isdigit():
                    found.add(int(rest_id))
            stack.extend(node.values())
        elif isinstance(node, list):
            stack.extend(node)
    return found


def _listed(raw) -> list:
    """The ids of the posts that are entries of their own on a page (`raw`, as
    X sent it). In a timeline that comes newest first these are in order, with
    no post of the timeline left out between two of them. The home timeline
    also has conversations, whose entries hold a post with the older ones it
    replies to: those are not among these, nor are ads."""
    found, stack = [], [raw]
    while stack:
        node = stack.pop()
        if isinstance(node, dict):
            entries = node.get("entries")
            for entry in entries if isinstance(entries, list) else []:
                kind, _, id = str(_at(entry, "entryId")).partition("-")
                if kind == "tweet" and id.isdigit():
                    found.append(id)
            stack.extend(node.values())
        elif isinstance(node, list):
            stack.extend(node)
    return found


def _cards(raw) -> list:
    """The cards on a page (`raw`, as X sent it): the id of the post each is
    on (a reposted or quoted post has its own) and the card's `legacy`. A
    post's card is beside its `rest_id`."""
    found, stack = [], [raw]
    while stack:
        node = stack.pop()
        if isinstance(node, dict):
            card = node.get("card")
            legacy = card.get("legacy") if isinstance(card, dict) else None
            if isinstance(legacy, dict) and "rest_id" in node:
                found.append((str(node["rest_id"]), legacy))
            stack.extend(node.values())
        elif isinstance(node, list):
            stack.extend(node)
    return found


def _translations(raw) -> dict:
    """X's translations of the posts on a page (`raw`, as X sent it), by post
    id (a reposted or quoted post has its own): of each, the `TRANSLATION_KEYS`
    of its `data`, as X gives them. X sends one only with a post it has
    translated already (`is_available`): one that somebody was shown in
    another language than it is in. `_untranslated` tells the others."""
    found, stack = {}, [raw]
    while stack:
        node = stack.pop()
        if isinstance(node, dict):
            held = node.get(TRANSLATION)
            if isinstance(held, dict) and held.get("is_available") and "rest_id" in node:
                data = held.get("data")
                text = data.get("translation") if isinstance(data, dict) else None
                if isinstance(text, str) and text.strip():
                    found[str(node["rest_id"])] = {key: data.get(key) for key in TRANSLATION_KEYS}
            stack.extend(node.values())
        elif isinstance(node, list):
            stack.extend(node)
    return found


def _untranslated(raw) -> dict:
    """The posts on a page (`raw`, as X sent it) that X can translate
    (`is_translatable`: written in another language than X is read in) and
    sent no translation with: by post id, the language X takes each to be in,
    empty where it names none."""
    found, stack = {}, [raw]
    while stack:
        node = stack.pop()
        if isinstance(node, dict):
            if node.get("is_translatable") is True and "rest_id" in node:
                held, legacy = node.get(TRANSLATION), node.get("legacy")
                if not (isinstance(held, dict) and held.get("is_available")):
                    language = legacy.get("lang") if isinstance(legacy, dict) else None
                    found[str(node["rest_id"])] = language if isinstance(language, str) else ""
            stack.extend(node.values())
        elif isinstance(node, list):
            stack.extend(node)
    return found


async def translate(args: str) -> str:
    """X's translations of `posts` (each an `id` and the `language` it is in),
    for those read without one (`untranslated`): `{"status": "ok",
    "translations": {id: ...}, "asked": [id, ...]}`, the translations as
    `_translations` gives them, and the posts that had their turn, whatever
    came of it. One request each, `MAX_TRANSLATIONS` at most, in the order
    given, as long as more than `reserve` are left of X's rate limit; the
    others are left for a later call. Nothing here fails."""
    options = json.loads(args)
    async with _lock:
        told, asked = await _translate(options["posts"], options.get("reserve", 0))
    return json.dumps({"status": "ok", "translations": told, "asked": asked})


async def _translate(posts: list, reserve: int):
    """What `translate` returns: the translations by post id, and the ids of
    the posts that had their turn."""
    from twscrape import NoAccountError
    from twscrape.queue_client import QueueClient

    told, asked, due = {}, [], []
    for post in posts:
        entry = _asked_translation(post["id"])
        if entry is None:
            due.append(post)
            continue
        asked.append(post["id"])
        if entry[1]:
            told[post["id"]] = entry[1]

    budget = _budgets.get(TRANSLATE_QUEUE)
    left = MAX_TRANSLATIONS
    if budget:
        ended = budget["reset"] <= time.time()
        left = min(left, (budget["limit"] if ended else budget["remaining"]) - reserve)
    due = due[: max(0, left)]
    if not due:
        return told, asked

    async def ask(http, post: dict):
        # Not through the client's own `get`: it sends no body, and it takes the
        # account out of use for an answer such as 403, which here is of one post.
        found = None
        try:
            body = {"content_type": "POST", "id": post["id"], "dst_lang": "en"}
            request = http.request("POST", TRANSLATE_URL, json=body)
            reply = await asyncio.wait_for(request, TRANSLATE_TIMEOUT)
            _note_least(TRANSLATE_QUEUE, reply)
            if reply.status_code == 429:
                _spent(TRANSLATE_QUEUE)
                return
            if reply.status_code == 200:
                found = _read_translation(reply.text, post["language"])
        except Exception:
            found = None
        _keep(_translated, MAX_TRANSLATED, post["id"], found)
        asked.append(post["id"])
        if found:
            told[post["id"]] = found

    try:
        queue = QueueClient(_api.pool, TRANSLATE_QUEUE, _api.debug, proxy=_api.proxy)
        async with queue as client:
            await asyncio.gather(*(ask(client.ctx.clt, post) for post in due))
    except NoAccountError:
        pass
    return told, asked


def _asked_translation(id: str):
    """The entry of `_translated` for the post `id`, while it is kept."""
    entry = _translated.get(id)
    return entry if entry and time.monotonic() - entry[0] <= TRANSLATED_TTL else None


def _note_least(queue: str, reply):
    """`_note_budget` for one of several requests under way at once, whose
    replies come in any order: the least that is left stands."""
    before = _budgets.get(queue)
    _note_budget(queue, reply)
    now = _budgets.get(queue)
    if before and before["reset"] == now["reset"] and before["remaining"] < now["remaining"]:
        _budgets[queue] = before


def _spent(queue: str):
    """X refused a request on `queue`: nothing is left until its window ends,
    a whole one from now where X does not say."""
    budget = _budgets.get(queue)
    if not budget or budget["reset"] <= time.time():
        limit = budget["limit"] if budget else 100
        budget = _budgets[queue] = {"limit": limit, "reset": int(time.time()) + 15 * 60}
    budget["remaining"] = 0


def _read_translation(text: str, language: str):
    """A translation as `_translations` gives one, from X's answer to a request
    for it, or None for an answer that has none. X streams it: a JSON object a
    line, each with the next piece of the text or what it marks in it (its
    links) under `result`; one it made before comes whole, in one line."""
    said, urls = [], []
    for line in text.splitlines():
        if not line.strip():
            continue
        result = json.loads(line).get("result")
        if not isinstance(result, dict):
            # It gave up on the way: half a text is none.
            return None
        said.append(result.get("text") or "")
        urls.extend((result.get("entities") or {}).get("urls") or [])
    said = "".join(said)
    if not said.strip():
        return None
    return {
        "translation": said,
        "source_language": language or None,
        "destination_language": "en",
        "entities": {"urls": urls},
    }


def _affiliations(raw) -> dict:
    """The labels X shows beside the names of the accounts on a page (`raw`,
    as X sent it), by user id: of each account that has one, the
    `AFFILIATION_KEYS` of its `label`, as X gives them. An account that
    belongs to a verified organization is labelled with the organization's
    name, its profile picture and the link to its account. A label is beside its account's `rest_id`,
    whichever post the account wrote; nothing is asked for."""
    found, stack = {}, [raw]
    while stack:
        node = stack.pop()
        if isinstance(node, dict):
            held = node.get(AFFILIATION)
            label = held.get("label") if isinstance(held, dict) else None
            if isinstance(label, dict) and label and "rest_id" in node:
                found[str(node["rest_id"])] = {key: label.get(key) for key in AFFILIATION_KEYS}
            stack.extend(node.values())
        elif isinstance(node, list):
            stack.extend(node)
    return found


def _disclosures(raw) -> dict:
    """What X says is disclosed about the posts on a page (`raw`, as X sent
    it), by post id (a reposted or quoted post has its own): the post's
    `DISCLOSURE`, as X gives it, where it holds anything. It is there because
    `init` turns `DISCLOSURE_FEATURES` on; nothing more is asked for."""
    found, stack = {}, [raw]
    while stack:
        node = stack.pop()
        if isinstance(node, dict):
            held = node.get(DISCLOSURE)
            if isinstance(held, dict) and held and "rest_id" in node:
                found[str(node["rest_id"])] = held
            stack.extend(node.values())
        elif isinstance(node, list):
            stack.extend(node)
    return found


def _tagged(raw) -> dict:
    """The accounts tagged in the media of the posts on a page (`raw`, as X
    sent it), by post id (a reposted or quoted post has its own), where any
    is (see `_people`). X sends them with each picture and video, which
    twscrape's models drop; nothing is asked for."""
    found, stack = {}, [raw]
    while stack:
        node = stack.pop()
        if isinstance(node, dict):
            if "rest_id" in node:
                people = _people(node)
                if people:
                    found[str(node["rest_id"])] = people
            stack.extend(node.values())
        elif isinstance(node, list):
            stack.extend(node)
    return found


def _people(post: dict) -> list:
    """The accounts tagged in the media of `post` (a post as X sends it), in
    order and once each, however many of its pictures they are tagged in: the
    `name` and `screen_name` of each, which is all X tells of them."""
    found = {}
    media = _at(post, "legacy", "extended_entities", "media")
    for item in media if isinstance(media, list) else []:
        tags = _at(item, "features", "all", "tags")
        for tag in tags if isinstance(tags, list) else []:
            handle = _at(tag, "screen_name")
            if _at(tag, "type") == "user" and isinstance(handle, str) and handle:
                person = {"name": tag.get("name"), "screen_name": handle}
                found.setdefault(handle.lower(), person)
    return list(found.values())


def _at(node, *path):
    """What `node` holds at `path`, a key a step; None where a step is missing."""
    for name in path:
        node = node.get(name) if isinstance(node, dict) else None
    return node


def _stocks(raw) -> dict:
    """The assets the posts on a page (`raw`, as X sent it) name, by post id
    (a reposted or quoted post has its own): of each cashtag X knows an asset
    by, in the order of the text and once each, the asset's `symbol` (X's id
    of it, its ticker: what `stock` is asked by) and its `name`, at most
    `MAX_STOCKS` a post. X marks such a cashtag among a post's `symbols` with
    a `tag`; nothing is asked for. X's own client shows its card on some of
    these posts only (those with a `cashtag_attachments`), which the replies
    twscrape's operations get do not tell."""
    found, stack = {}, [raw]
    while stack:
        node = stack.pop()
        if isinstance(node, dict):
            if "rest_id" in node:
                named = _named(node)
                if named:
                    found[str(node["rest_id"])] = named
            stack.extend(node.values())
        elif isinstance(node, list):
            stack.extend(node)
    return found


def _named(post: dict) -> list:
    """The assets `post` (a post as X sends it) names with its cashtags (see
    `_stocks`). A long post's are those of its whole text (`note_tweet`), of
    which `legacy` has only the start."""

    def start(symbol):
        indices = _at(symbol, "indices")
        first = indices[0] if isinstance(indices, list) and indices else 0
        return first if isinstance(first, int) else 0

    symbols = _at(post, "note_tweet", "note_tweet_results", "result", "entity_set", "symbols")
    if not isinstance(symbols, list):
        symbols = _at(post, "legacy", "entities", "symbols")
    if not isinstance(symbols, list):
        return []
    found = []
    for symbol in sorted(symbols, key=start):
        id = _at(symbol, "tag", "rest_id")
        if isinstance(id, str) and id and all(entry["symbol"] != id for entry in found):
            found.append({"symbol": id, "name": _at(symbol, "tag", "info", "info", "name")})
    return found[:MAX_STOCKS]


def _plays(card: dict):
    """What `card` (a card's `legacy`) is for, when that is a broadcast or a
    Space, or None: `{"kind": "broadcast" or "space", "id": ..., "card":
    {...}}`. twscrape keeps a broadcast card's title, link and picture and of
    a Space's only its link, so `card` holds the card's values as X sends them,
    by key: a string, a boolean, or a picture's `image_value` (`url`, `width`,
    `height`). `id` is X's id of the broadcast or the Space."""
    kind = PLAYING_CARDS.get(str(card.get("name", "")).rpartition(":")[2])
    if not kind:
        return None
    values = {}
    for binding in card.get("binding_values") or []:
        value = binding.get("value") if isinstance(binding, dict) else None
        if not isinstance(value, dict):
            continue
        for held in ("string_value", "boolean_value", "image_value"):
            if held in value:
                values[binding.get("key")] = value[held]
                break
    if kind == "space":
        id = values.get("id")
    else:
        # The Periscope card names its broadcast only in its link.
        link = values.get("broadcast_url") or values.get("url")
        last = link.split("?")[0].rstrip("/").rpartition("/")[2] if isinstance(link, str) else None
        id = values.get("broadcast_id") or last
    ids = _ids([id])
    return {"kind": kind, "id": ids[0], "card": values} if ids else None


def _ids(ids) -> list:
    """Those of `ids` that can be X's ids of broadcasts and Spaces, each once."""
    found = []
    for id in ids if isinstance(ids, list) else []:
        plain = isinstance(id, str) and id.replace("_", "").replace("-", "").isalnum()
        if plain and id.isascii() and len(id) <= 64 and id not in found:
            found.append(id)
    return found


async def _playing(found: dict):
    """Adds to each of `found` (what `_plays` gave, by post id) what X tells
    of the broadcast or the Space beyond its card: `info` (its state, title,
    start and end, how many watch or watched, whether it can be replayed, and
    the media key it plays by; a broadcast's from `_show`, a Space's from
    `_space`; None when X did not tell) and whose it is: a Space's `user`
    (its host, None when unknown) or a broadcast's `owner`, the user id whose
    profile the caller looks up."""
    wanted = _ids([entry["id"] for entry in found.values() if entry["kind"] == "broadcast"])
    shown = await _show(wanted) if wanted else {}
    budget = [MAX_SPACE_LOOKUPS]
    # The newest post first: when not every Space can be asked about, those
    # at the top of the feed are, and the rest wait for a later poll.
    newest = lambda post: int(post) if str(post).isdigit() else 0
    for post in sorted(found, key=newest, reverse=True):
        entry = found[post]
        if entry["kind"] == "space":
            space = await _space(entry["id"], budget)
            entry["info"], entry["user"] = space or (None, None)
            continue
        info = entry["info"] = shown.get(entry["id"])
        owner = entry["card"].get("broadcaster_twitter_id") or (info or {}).get("twitter_user_id")
        entry["owner"] = str(owner) if owner and str(owner).isdigit() else None


async def _show(ids: list) -> dict:
    """X's record of each of the broadcasts `ids` (`SHOW_KEYS` of it), by id,
    asked `SHOW_BATCH` at a time. A request that fails (X's limit on it, most
    likely) leaves the rest out: a broadcast then shows by its card alone."""
    from twscrape.queue_client import QueueClient

    found = {}
    for start in range(0, len(ids), SHOW_BATCH):
        params = {"ids": ids[start : start + SHOW_BATCH], "include_events": "true"}
        try:
            queue = QueueClient(_api.pool, SHOW_QUEUE, _api.debug, proxy=_api.proxy)
            async with queue as client:
                reply = await client.get(SHOW_URL, params=params)
            records = reply.json().get("broadcasts") if reply is not None else None
        except Exception:
            break
        for id, record in (records if isinstance(records, dict) else {}).items():
            # X answers `{}` for an id it does not know.
            if isinstance(record, dict) and record:
                found[id] = {key: record[key] for key in SHOW_KEYS if key in record}
    return found


async def _space(id: str, budget: list):
    """The Space `id`: `(info, host)`, its metadata (`SPACE_KEYS` of it) and
    its host under the names of twscrape's `User.dict()`, or None when X does
    not show it or could not be asked. Kept as `_spaces` says; asking takes
    one of `budget[0]` requests, and none is made once they are spent or X's
    limit was met (which spends them)."""
    from twscrape import NoAccountError

    entry = _spaces.get(id)
    if entry is not None:
        ended = entry[1] is not None and str(entry[1][0].get("state", "")).lower() == "ended"
        if time.monotonic() - entry[0] <= (ENDED_SPACE_TTL if ended else SPACE_TTL):
            return entry[1]
    if budget[0] <= 0:
        return entry[1] if entry else None
    budget[0] -= 1
    try:
        reply = await _api._gql_item(OP_SPACE, {"id": id, **SPACE_VARIABLES})
        space = reply.json()["data"]["audioSpace"] if reply is not None else None
        metadata = space["metadata"]
        info = {key: metadata[key] for key in SPACE_KEYS if key in metadata}
        found = (info, _host(metadata.get("creator_results")))
    except NoAccountError:
        budget[0] = 0
        return entry[1] if entry else None
    except Exception:
        found = None
    return _keep(_spaces, MAX_SPACES, id, found)[1]


def _host(results):
    """A Space's host (its `creator_results`) under the names of twscrape's
    `User.dict()`, as far as Overlord reads them; None without a handle. X
    sends a user's name and picture in `legacy`, or in the newer objects
    beside it."""
    user = results.get("result") if isinstance(results, dict) else None
    if not isinstance(user, dict):
        return None
    part = lambda name: user.get(name) if isinstance(user.get(name), dict) else {}
    legacy, core, verification = part("legacy"), part("core"), part("verification")
    username = legacy.get("screen_name") or core.get("screen_name")
    if not username:
        return None
    blue = user.get("is_blue_verified", verification.get("is_blue_verified"))
    return {
        "id_str": str(user.get("rest_id") or ""),
        "url": f"https://x.com/{username}",
        "username": username,
        "displayname": legacy.get("name") or core.get("name") or "",
        "profileImageUrl": legacy.get("profile_image_url_https") or part("avatar").get("image_url") or "",
        "protected": legacy.get("protected", part("privacy").get("protected")),
        "blue": blue,
        "blueType": legacy.get("verified_type") or verification.get("verified_type"),
    }


def _poll(card: dict):
    """What `card` (a card's `legacy`) holds of a poll beyond twscrape's
    `PollCard`, or None when that is nothing (or `card` is no poll): `images`,
    the picture of each choice as X gives it (its `image_value`: `url`,
    `width`, `height`), None for a choice without one, when any has one; and
    `ends_at`, when voting closes or closed, as X writes it (ISO 8601). The
    choices are counted as twscrape counts them, so the pictures are in the
    order of its options."""
    values = {}
    for binding in card.get("binding_values") or []:
        if isinstance(binding, dict) and isinstance(binding.get("value"), dict):
            values[binding.get("key")] = binding["value"]

    images = []
    for choice in range(1, MAX_POLL_CHOICES + 1):
        if f"choice{choice}_label" not in values or f"choice{choice}_count" not in values:
            break
        # X sends each picture under several names, at the same size.
        names = (f"choice{choice}_image_original", f"choice{choice}_image")
        found = (values.get(name, {}).get("image_value") for name in names)
        images.append(next((image for image in found if isinstance(image, dict)), None))
    if not images:
        return None

    poll = {}
    if any(images):
        poll["images"] = images
    ends_at = values.get("end_datetime_utc", {}).get("string_value")
    if isinstance(ends_at, str):
        poll["ends_at"] = ends_at
    return poll or None


async def _reply_profiles(tweets, also=()) -> dict:
    """The profiles of the people `tweets` (or the posts they repost) reply
    to, and of the users `also` (ids: those whose broadcasts the posts' cards
    are for), by user id: from the pages read and earlier searches, else
    asked of X, up to `MAX_PROFILE_LOOKUPS`. A failed lookup leaves the rest
    for later: a missing picture is not worth failing the search."""
    ids = []
    for tweet in tweets:
        for post in (tweet, tweet.retweetedTweet):
            # Without a parent post it starts with a mention, and is no reply.
            to = post.inReplyToUser if post and post.inReplyToTweetIdStr else None
            if to and to.id_str and to.id_str not in ids:
                ids.append(to.id_str)
    ids.extend(id for id in also if id not in ids)

    found, lookups, can_ask = {}, 0, True
    for id in ids:
        entry = _profiles.get(id)
        if entry is None or time.monotonic() - entry[0] > PROFILE_TTL:
            if not can_ask or lookups >= MAX_PROFILE_LOOKUPS:
                continue
            lookups += 1
            try:
                user = await _api.user_by_id(int(id))
            except Exception:
                # Most likely X's limit on profile lookups (NoAccountError).
                can_ask = False
                continue
            entry = _remember(id, user.dict() if user else None)
        if entry[1] is not None:
            found[id] = entry[1]
    return found


async def _nested_quotes(
    tweets: dict,
    translations: dict,
    untranslated: dict,
    affiliations: dict,
    disclosures: dict,
    tagged: dict,
) -> dict:
    """The posts that the posts `tweets` quote (or the posts they repost
    quote) quote in turn, where X sent only their id, by that id: from the
    pages read (`tweets`, by post id) and earlier searches, else asked of X
    with `tweet_details_raw`, up to `MAX_QUOTE_LOOKUPS`. X's limit on that
    queue leaves the rest for later: a post inside a quoted post is not worth
    failing the search. One X does not show, or twscrape cannot read, is not
    asked for again while it is remembered. X's translation of a post asked
    for so, when its reply has one, joins `translations` (by post id), and is
    remembered with the post; the language of one X can translate and sent none
    with joins `untranslated`. So is the label of its author, which joins
    `affiliations` (by user id) unless a page read told the account's, what is
    disclosed about the post, which joins `disclosures` (by post id), and who
    is tagged in its media, which joins `tagged` (by post id)."""
    from twscrape import NoAccountError

    ids = []
    for tweet in tweets.values():
        for post in (tweet, tweet.retweetedTweet):
            quoted = post.quotedTweet if post else None
            id = quoted.quotedTweetIdStr if quoted and not quoted.quotedTweet else None
            if id and id.isdigit() and id not in ids:
                ids.append(id)

    found, lookups, can_ask = {}, 0, True
    for id in ids:
        read = tweets.get(int(id))
        if read:
            found[id] = _bare(read)
            continue
        entry = _quotes.get(id)
        if entry is None or time.monotonic() - entry[0] > QUOTE_TTL:
            if not can_ask or lookups >= MAX_QUOTE_LOOKUPS:
                continue
            lookups += 1
            try:
                entry = await _look_up(id)
            except NoAccountError:
                can_ask = False
                continue
            except Exception:
                entry = _keep(_quotes, MAX_QUOTES, id, None)
        kept = entry[1]
        if kept is not None:
            found[id] = kept["post"]
            if kept["translation"]:
                translations[id] = kept["translation"]
            if kept["untranslated"] is not None:
                untranslated[id] = kept["untranslated"]
            if kept["label"]:
                affiliations.setdefault(kept["author"], kept["label"])
            if kept["disclosure"]:
                disclosures[id] = kept["disclosure"]
            if kept["tagged"]:
                tagged[id] = kept["tagged"]
    return found


async def _look_up(id: str):
    """Asks X for the post `id`, one request, and remembers it (`_quotes`):
    the entry of what it found, a dict of the `post` as `_bare` gives it, its
    `author` (a user id) and, each None without one, what twscrape's model
    leaves out of it: X's `translation`, the language it is in where X can
    make one and sent none (`untranslated`), the author's `label`, the
    `disclosure`, who is `tagged` in its media and the rest of its `poll`
    (`_poll`). The entry of None for one X does not show. Raises what
    twscrape does, and then remembers nothing."""
    from twscrape.models import parse_tweet

    # `tweet_details` (twscrape 0.22.0), keeping X's reply for what the model
    # leaves out.
    reply = await _api.tweet_details_raw(int(id))
    tweet = parse_tweet(reply, int(id)) if reply else None
    kept = None
    if tweet:
        raw = reply.json()
        author = tweet.user.id_str if tweet.user else None
        polls = (_poll(card) for post, card in _cards(raw) if post == id)
        kept = {
            "post": _bare(tweet),
            "author": author,
            "translation": _translations(raw).get(id),
            "untranslated": _untranslated(raw).get(id),
            "label": _affiliations(raw).get(author) if author else None,
            "disclosure": _disclosures(raw).get(id),
            "tagged": _tagged(raw).get(id),
            "poll": next((poll for poll in polls if poll), None),
        }
    return _keep(_quotes, MAX_QUOTES, id, kept)


def _bare(tweet) -> dict:
    """`tweet` as `Tweet.dict()` gives it, without the posts it quotes and
    reposts: as a post inside a quoted post, or one previewed alone, it shows
    neither."""
    post = tweet.dict()
    post["quotedTweet"] = post["retweetedTweet"] = None
    return post


def _remember_authors(tweet, labels: dict):
    """Keeps the profiles of `tweet`'s author and of the posts it reposts or
    quotes (and the post its quote quotes, when the page held it), with their
    `labels` (`_affiliations`): the people posts reply to are often among
    them, and so are those whose profile a reader asks for."""
    quoted = tweet.quotedTweet
    for post in (tweet, tweet.retweetedTweet, quoted, quoted and quoted.quotedTweet):
        if post and post.user and post.user.id_str and post.user.profileImageUrl:
            _remember(post.user.id_str, _labelled(post.user, labels))


def _labelled(user, labels: dict) -> dict:
    """`user` as twscrape gives it, with the label X shows beside its name, if
    it has one, as its `affiliation`: twscrape drops it."""
    label = labels.get(user.id_str)
    return {**user.dict(), "affiliation": label} if label else user.dict()


def _remember(id: str, profile):
    return _keep(_profiles, MAX_PROFILES, id, profile)


def _keep(store: dict, limit: int, id: str, value):
    """Stores `value` in `store` as its newest entry, dropping the oldest
    ones past `limit`."""
    store.pop(id, None)
    entry = store[id] = (time.monotonic(), value)
    while len(store) > limit:
        del store[next(iter(store))]
    return entry


async def _unavailable(queue: str) -> dict:
    """Why no account can serve `queue`: the session was rejected, X suspended
    the account (twscrape keeps it active but `restricted`: X refuses it
    searches, with no lock that ends), or X's rate limit."""
    accounts = await _api.pool.get_all()
    active = [account for account in accounts if account.active]
    if not active:
        messages = [account.error_msg for account in accounts if account.error_msg]
        return {"status": "unauthorized", "message": messages[0] if messages else None}

    now = datetime.now(timezone.utc)
    waits = [
        (account.locks[queue] - now).total_seconds()
        for account in active
        if queue in account.locks
    ]
    if all(account.restricted for account in active) and all(wait <= 0 for wait in waits):
        return {"status": "unauthorized", "message": "X suspended the account"}
    return {"status": "rate_limited", "retry_after": max(0, round(min(waits))) if waits else None}


def _json_default(value):
    if isinstance(value, datetime):
        return value.isoformat()
    return str(value)
