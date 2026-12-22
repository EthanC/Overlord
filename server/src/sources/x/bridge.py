"""Overlord's bridge to twscrape, which makes every request to X.

Built into the server and run by its embedded Python (server/src/python.rs);
`TwscrapeApi` in server/src/sources/x/mod.rs is the only caller. Each function
takes one JSON string and returns one. The bridge maps nothing: tweets go back
as twscrape's own models, and Rust turns them into posts; trends go back as X's
own objects (twscrape's `Trend` model drops a story's picture and context), and
Rust turns them into list items.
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

_api = None
# One request at a time: a second one would find the account busy.
_lock = None
# User id -> (monotonic time stored, `User.dict()`, or None for an account X
# would not show), oldest first.
_profiles = {}
# Post id -> (monotonic time stored, the post as `_bare` gives it, or None for
# one X would not show or twscrape could not read), oldest first.
_quotes = {}
# Queue -> X's rate limit on it, as the last response that told it did:
# `{"limit", "remaining", "reset"}` (requests a window allows, requests left
# in this one, and when it ends in seconds since the Unix epoch).
_budgets = {}


async def init(args: str) -> str:
    """Opens the accounts database `db` and stores the session `cookies` in it."""
    global _api, _lock
    try:
        from twscrape import API
    except ImportError as err:
        raise RuntimeError(
            f"twscrape is not installed for the embedded Python ({err}); "
            "see OVERLORD_PYTHON_PATH in AGENTS.md"
        ) from err

    options = json.loads(args)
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
    posts' polls, their choices' pictures and their end (see `_polls`);
    `budget`, X's rate limit on searches as its last response told it (see
    `_budgets`; null before X has told one), by which Overlord paces the
    feeds that refresh as often as X allows.
    """
    from twscrape.api import OP_SearchTimeline

    options = json.loads(args)
    # `search_raw` (twscrape 0.21.1) with ARTICLE_TOGGLES: the same request.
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
    tweets, polls = {}, {}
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
                    polls.update(_polls(raw))
                    for tweet in parse_tweets(page):
                        if tweet.id in ads:
                            continue
                        _remember_authors(tweet)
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
        users = await _reply_profiles(tweets.values())
        quotes = await _nested_quotes(tweets)

    found = [tweet.dict() for tweet in tweets.values()]
    reply = {
        "status": "ok",
        "tweets": found,
        "users": users,
        "quotes": quotes,
        "polls": polls,
        "budget": _budgets.get(queue),
    }
    return json.dumps(reply, default=_json_default)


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


def _polls(raw) -> dict:
    """What the polls on a page (`raw`, as X sent it) hold that twscrape's
    `PollCard` drops, by the id of the post asking each (a reposted or quoted
    post has its own): see `_poll`. A post's card is beside its `rest_id`."""
    found, stack = {}, [raw]
    while stack:
        node = stack.pop()
        if isinstance(node, dict):
            card = node.get("card")
            legacy = card.get("legacy") if isinstance(card, dict) else None
            if isinstance(legacy, dict) and "rest_id" in node:
                poll = _poll(legacy)
                if poll:
                    found[str(node["rest_id"])] = poll
            stack.extend(node.values())
        elif isinstance(node, list):
            stack.extend(node)
    return found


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


async def _reply_profiles(tweets) -> dict:
    """The profiles of the people `tweets` (or the posts they repost) reply
    to, by user id: from the pages read and earlier searches, else asked of X,
    up to `MAX_PROFILE_LOOKUPS`. A failed lookup leaves the rest for later:
    a missing picture is not worth failing the search."""
    ids = []
    for tweet in tweets:
        for post in (tweet, tweet.retweetedTweet):
            # Without a parent post it starts with a mention, and is no reply.
            to = post.inReplyToUser if post and post.inReplyToTweetIdStr else None
            if to and to.id_str and to.id_str not in ids:
                ids.append(to.id_str)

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


async def _nested_quotes(tweets: dict) -> dict:
    """The posts that the posts `tweets` quote (or the posts they repost
    quote) quote in turn, where X sent only their id, by that id: from the
    pages read (`tweets`, by post id) and earlier searches, else asked of X
    with `tweet_details`, up to `MAX_QUOTE_LOOKUPS`. X's limit on that queue
    leaves the rest for later: a post inside a quoted post is not worth
    failing the search. One X does not show, or twscrape cannot read, is not
    asked for again while it is remembered."""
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
                tweet = await _api.tweet_details(int(id))
            except NoAccountError:
                can_ask = False
                continue
            except Exception:
                tweet = None
            entry = _keep(_quotes, MAX_QUOTES, id, _bare(tweet) if tweet else None)
        if entry[1] is not None:
            found[id] = entry[1]
    return found


def _bare(tweet) -> dict:
    """`tweet` as `Tweet.dict()` gives it, without the posts it quotes and
    reposts: as a post inside a quoted post it shows neither."""
    post = tweet.dict()
    post["quotedTweet"] = post["retweetedTweet"] = None
    return post


def _remember_authors(tweet):
    """Keeps the profiles of `tweet`'s author and of the posts it reposts or
    quotes (and the post its quote quotes, when the page held it): the people
    posts reply to are often among them."""
    quoted = tweet.quotedTweet
    for post in (tweet, tweet.retweetedTweet, quoted, quoted and quoted.quotedTweet):
        if post and post.user and post.user.id_str and post.user.profileImageUrl:
            _remember(post.user.id_str, post.user.dict())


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
    """Why no account can serve `queue`: the session was rejected, or X's rate
    limit."""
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
    return {"status": "rate_limited", "retry_after": max(0, round(min(waits))) if waits else None}


def _json_default(value):
    if isinstance(value, datetime):
        return value.isoformat()
    return str(value)
