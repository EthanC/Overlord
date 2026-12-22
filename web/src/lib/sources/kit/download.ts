// Downloading a picture or video from the media viewer: the original file, under its own name
// and type; and saving the frame a video or an animated image shows as a PNG.

const EXTENSIONS: Record<string, string> = {
	'image/jpeg': 'jpg',
	'image/png': 'png',
	'image/apng': 'apng',
	'image/gif': 'gif',
	'image/webp': 'webp',
	'image/avif': 'avif',
	'image/svg+xml': 'svg',
	'image/bmp': 'bmp',
	'image/tiff': 'tif',
	'image/x-icon': 'ico',
	'video/mp4': 'mp4',
	'video/webm': 'webm',
	'video/ogg': 'ogv',
	'video/quicktime': 'mov',
	'video/x-matroska': 'mkv'
};

/** Longest file name offered, in characters. */
const MAX_NAME = 200;

/** Path separators, characters file systems reject, and control characters. */
// oxlint-disable-next-line no-control-regex
const UNSAFE = /[/\\:*?"<>|\u0000-\u001f\u007f]/g;

/** `name` without `UNSAFE` characters. */
function sanitize(name: string): string {
	return name.replace(UNSAFE, '').trim().slice(0, MAX_NAME);
}

/** The file name a `Content-Disposition` header gives, if any. */
export function dispositionName(header: string | null | undefined): string | undefined {
	if (!header) return undefined;
	const encoded = /filename\*\s*=\s*[^']*'[^']*'([^;]+)/i.exec(header)?.[1];
	if (encoded) {
		try {
			return sanitize(decodeURIComponent(encoded.trim().replace(/^"|"$/g, ''))) || undefined;
		} catch {
			// Malformed: fall through to the plain parameter.
		}
	}
	const plain = /filename\s*=\s*(?:"([^"]*)"|([^;]+))/i.exec(header);
	return sanitize(plain?.[1] ?? plain?.[2] ?? '') || undefined;
}

/** The MIME type of a `data:` URL, if it has one. */
export function dataUrlType(url: string): string | undefined {
	return /^data:([^;,]+)/i.exec(url)?.[1]?.toLowerCase();
}

/**
 * Name to save a file as: the server's (`Content-Disposition`), else the URL's last path
 * segment, else `fallback`. An extension from `type` is added where the name has none.
 */
export function downloadName(
	url: string,
	type: string | undefined,
	fallback: string,
	disposition?: string | null
): string {
	const extension = type ? EXTENSIONS[type.split(';')[0]?.trim().toLowerCase() ?? ''] : undefined;
	const withExtension = (name: string) =>
		extension && !/\.[a-z0-9]{1,5}$/i.test(name) ? `${name}.${extension}` : name;

	const fromServer = dispositionName(disposition);
	if (fromServer) return fromServer;
	if (!url.startsWith('data:')) {
		try {
			// A path on this server (`/demo/a.mp4`) has a name too; the base only resolves it.
			const last = new URL(url, 'http://localhost').pathname.split('/').pop() ?? '';
			const name = sanitize(decodeURIComponent(last));
			if (name) return withExtension(name);
		} catch {
			// Not a URL, or a malformed escape: use the fallback.
		}
	}
	return withExtension(fallback);
}

/**
 * Saves the picture or video at `url` as a file. Files the page cannot read (another origin
 * without CORS) open in a new tab instead, where the browser can save them.
 */
export async function downloadMedia(url: string, fallback: string): Promise<void> {
	let blob: Blob;
	let disposition: string | null = null;
	try {
		const response = await fetch(url, { credentials: 'omit', referrerPolicy: 'no-referrer' });
		if (!response.ok) throw new Error(`HTTP ${response.status}`);
		disposition = response.headers.get('content-disposition');
		blob = await response.blob();
	} catch {
		if (url.startsWith('data:')) throw new Error('The file could not be read.');
		window.open(url, '_blank', 'noopener,noreferrer');
		return;
	}
	saveBlob(blob, downloadName(url, blob.type || dataUrlType(url), fallback, disposition));
}

/** Saves `blob` as a file named `name`. */
export function saveBlob(blob: Blob, name: string) {
	const href = URL.createObjectURL(blob);
	const link = document.createElement('a');
	link.href = href;
	link.download = name;
	link.rel = 'noopener';
	document.body.append(link);
	link.click();
	link.remove();
	// The download has started by now; keep the URL a little longer for slow browsers.
	setTimeout(() => URL.revokeObjectURL(href), 10_000);
}

/**
 * Name to save a frame of the video at `url` as: the video's name (`downloadName`, else
 * `fallback`) without its extension, then the frame's time, `-01m23.456s`, then `.png`.
 */
export function frameName(url: string, fallback: string, time: number): string {
	const base = baseName(url, fallback);
	const millis = Math.max(0, Math.round(time * 1000));
	const minutes = String(Math.floor(millis / 60_000)).padStart(2, '0');
	const seconds = ((millis % 60_000) / 1000).toFixed(3).padStart(6, '0');
	return `${base}-${minutes}m${seconds}s.png`;
}

/**
 * Name to save frame `frame` (from 0) of the animated image at `url` as: the image's name
 * (`downloadName`, else `fallback`) without its extension, then `-frame-N`, then `.png`.
 */
export function imageFrameName(url: string, fallback: string, frame: number): string {
	return `${baseName(url, fallback)}-frame-${Math.max(0, Math.floor(frame)) + 1}.png`;
}

/** The name of the file at `url` (else `fallback`), without its extension. */
function baseName(url: string, fallback: string): string {
	return downloadName(url, undefined, fallback).replace(/\.[a-z0-9]{1,5}$/i, '') || fallback;
}

/** How long a CORS copy of a video or image may take to reach the frame, in milliseconds. */
const COPY_TIMEOUT_MS = 20_000;

/**
 * `source` drawn at `width` x `height`, as a PNG. Throws a `SecurityError` when the page may
 * not read it (another origin, loaded without CORS).
 */
export function encodePng(source: CanvasImageSource, width: number, height: number): Promise<Blob> {
	const canvas = document.createElement('canvas');
	canvas.width = width;
	canvas.height = height;
	const context = canvas.getContext('2d');
	if (!context) throw new Error('The frame could not be drawn.');
	context.drawImage(source, 0, 0, width, height);
	// A tainted canvas (another origin, read without CORS) throws here.
	return new Promise((resolve, reject) =>
		canvas.toBlob(
			(blob) => (blob ? resolve(blob) : reject(new Error('The frame could not be encoded.'))),
			'image/png'
		)
	);
}

/** The frame `video` shows, at its own size, as a PNG (see `encodePng`). */
function encodeFrame(video: HTMLVideoElement): Promise<Blob> {
	return encodePng(video, video.videoWidth, video.videoHeight);
}

/**
 * The frame at `time` of the video at `url`, read by a hidden copy that asks for it with CORS.
 * The viewer's own video plays without CORS, so it plays from any host, but then its pixels are
 * hidden from the page; most media hosts (X's `video.twimg.com` too) share them when asked.
 */
function copyFrame(url: string, time: number): Promise<Blob> {
	const copy = document.createElement('video');
	copy.crossOrigin = 'anonymous';
	copy.muted = true;
	copy.preload = 'auto';
	copy.playsInline = true;
	return new Promise<Blob>((resolve, reject) => {
		const timer = setTimeout(
			() => reject(new Error('The video took too long to load.')),
			COPY_TIMEOUT_MS
		);
		const done = () => clearTimeout(timer);
		copy.addEventListener('error', () => {
			done();
			reject(new Error("The video's host does not allow saving its frames."));
		});
		copy.addEventListener('loadedmetadata', () => {
			copy.currentTime = Math.min(time, Math.max(0, copy.duration || time));
		});
		copy.addEventListener('seeked', () => {
			done();
			encodeFrame(copy).then(resolve, () =>
				reject(new Error("The video's host does not allow saving its frames."))
			);
		});
		copy.src = url;
	}).finally(() => {
		copy.removeAttribute('src');
		copy.load();
	});
}

/**
 * Saves the frame `video` shows as a PNG at its own size, named by `frameName`. A video the
 * page may not read (another origin, played without CORS) is read again through `copyFrame`;
 * that fails only when its host does not allow CORS either.
 */
export async function saveFrame(video: HTMLVideoElement, fallback: string): Promise<void> {
	if (video.readyState < HTMLMediaElement.HAVE_CURRENT_DATA || !video.videoWidth) {
		throw new Error('The video has no frame to save yet.');
	}
	const url = video.currentSrc || video.src;
	const time = video.currentTime;
	let blob: Blob;
	try {
		blob = await encodeFrame(video);
	} catch (error) {
		if (!(error instanceof DOMException && error.name === 'SecurityError')) throw error;
		blob = await copyFrame(url, time);
	}
	saveBlob(blob, frameName(url, fallback, time));
}

/**
 * The loaded `image` as a PNG, at its own size. An animated one gives its first frame: a canvas
 * gets no other from an `<img>` (`AnimationPlayer.capture` reads the frame shown). An image of
 * another origin loaded without CORS is read again by a copy that asks for it with CORS.
 */
export async function imageFrame(image: HTMLImageElement): Promise<Blob> {
	const { naturalWidth: width, naturalHeight: height } = image;
	if (!image.complete || !width || !height) throw new Error('The image has not loaded yet.');
	try {
		return await encodePng(image, width, height);
	} catch (error) {
		if (!(error instanceof DOMException && error.name === 'SecurityError')) throw error;
	}
	const copy = new Image();
	copy.crossOrigin = 'anonymous';
	copy.referrerPolicy = 'no-referrer';
	copy.src = image.currentSrc || image.src;
	try {
		await Promise.race([
			copy.decode(),
			new Promise((_, reject) => setTimeout(() => reject(new Error('timeout')), COPY_TIMEOUT_MS))
		]);
		return await encodePng(copy, copy.naturalWidth, copy.naturalHeight);
	} catch {
		throw new Error("The image's host does not allow saving its frames.");
	}
}
