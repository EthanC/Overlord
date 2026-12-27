import { describe, expect, it } from 'vitest';

import type { JsonValue } from '#lib/api/types.ts';
import {
	animationBadge,
	formatTime,
	GALLERY_ASPECT,
	galleryLabel,
	galleryLayout,
	galleryMedia,
	hideLabel,
	imageFormat,
	isAudio,
	isSafeImageUrl,
	isSafeVideoUrl,
	MAX_GALLERY_MEDIA,
	MAX_GALLERY_TILES,
	mediaCount,
	payloadMedia,
	revealLabel,
	singleAspect,
	spokenTime,
	tileLabel,
	tileTooltip,
	viewsLabel
} from './gallery';

describe('galleryLayout', () => {
	for (let count = 1; count <= MAX_GALLERY_MEDIA; count++) {
		it(`fills the grid exactly once with ${count} image${count === 1 ? '' : 's'}`, () => {
			const layout = galleryLayout(count);
			const shown = Math.min(count, MAX_GALLERY_TILES);
			expect(layout.tiles.map((tile) => tile.index)).toEqual([...Array(shown).keys()]);
			expect(layout.hidden).toBe(count - shown);

			const cells = new Map<string, number>();
			for (const tile of layout.tiles) {
				expect(tile.column + tile.columnSpan - 1).toBeLessThanOrEqual(layout.columns);
				expect(tile.row + tile.rowSpan - 1).toBeLessThanOrEqual(layout.rows);
				for (let c = tile.column; c < tile.column + tile.columnSpan; c++) {
					for (let r = tile.row; r < tile.row + tile.rowSpan; r++) {
						const key = `${c},${r}`;
						expect(cells.has(key), `cell ${key} is covered twice`).toBe(false);
						cells.set(key, tile.index);
					}
				}
			}
			expect(cells.size).toBe(layout.columns * layout.rows);
		});
	}

	it('caps galleries at the maximum and handles nothing', () => {
		expect(galleryLayout(0).tiles).toEqual([]);
		expect(galleryLayout(-3).tiles).toEqual([]);
		expect(galleryLayout(MAX_GALLERY_MEDIA + 5).hidden).toBe(MAX_GALLERY_MEDIA - MAX_GALLERY_TILES);
	});
});

describe('singleAspect', () => {
	it('keeps the image aspect within range', () => {
		expect(singleAspect({ width: 1200, height: 900 })).toBeCloseTo(4 / 3);
		expect(singleAspect({ width: 900, height: 1600 })).toBeCloseTo(9 / 16);
		expect(singleAspect({ width: 100, height: 1000 })).toBe(1 / 2);
		expect(singleAspect({ width: 5000, height: 100 })).toBe(3);
	});

	it('falls back without a size', () => {
		expect(singleAspect({})).toBe(GALLERY_ASPECT);
		expect(singleAspect({ width: 100 })).toBe(GALLERY_ASPECT);
		expect(singleAspect({ width: 0, height: 100 })).toBe(GALLERY_ASPECT);
	});
});

describe('isSafeImageUrl', () => {
	it('accepts http(s) and image data URLs', () => {
		expect(isSafeImageUrl('https://example.com/a.jpg')).toBe(true);
		expect(isSafeImageUrl('http://example.com/a.jpg')).toBe(true);
		expect(isSafeImageUrl('data:image/png;base64,AAAA')).toBe(true);
		expect(isSafeImageUrl('data:image/svg+xml,%3Csvg%3E')).toBe(true);
	});

	it('accepts paths on this server', () => {
		expect(isSafeImageUrl('/demo/aurora.webp')).toBe(true);
	});

	it('rejects everything else', () => {
		expect(isSafeImageUrl('javascript:alert(1)')).toBe(false);
		expect(isSafeImageUrl('data:text/html,<b>')).toBe(false);
		expect(isSafeImageUrl('file:///etc/passwd')).toBe(false);
		expect(isSafeImageUrl('relative.png')).toBe(false);
		expect(isSafeImageUrl('//evil.example/a.png')).toBe(false);
		expect(isSafeImageUrl('')).toBe(false);
	});
});

describe('isSafeVideoUrl', () => {
	it('accepts http(s) and paths on this server only', () => {
		expect(isSafeVideoUrl('https://example.com/a.mp4')).toBe(true);
		expect(isSafeVideoUrl('/demo/aurora.mp4')).toBe(true);
		expect(isSafeVideoUrl('data:video/mp4;base64,AAAA')).toBe(false);
		expect(isSafeVideoUrl('javascript:alert(1)')).toBe(false);
		expect(isSafeVideoUrl('//evil.example/a.mp4')).toBe(false);
	});
});

describe('galleryMedia', () => {
	it('keeps valid images and drops the rest', () => {
		const value: JsonValue = [
			{ url: 'https://example.com/1.jpg', width: 800, height: 600, alt: ' A cat ' },
			{ url: 'javascript:alert(1)' },
			'https://example.com/not-an-object.jpg',
			null,
			{ url: 'https://example.com/2.jpg', width: 800, height: -1, alt: '  ' },
			{ width: 10, height: 10 }
		];
		expect(galleryMedia(value)).toEqual([
			{ type: 'image', url: 'https://example.com/1.jpg', width: 800, height: 600, alt: 'A cat' },
			{ type: 'image', url: 'https://example.com/2.jpg' }
		]);
	});

	it('keeps videos, their posters, lengths and looping, in order', () => {
		const value: JsonValue = [
			{
				type: 'video',
				url: '/demo/a.mp4',
				poster: '/demo/a.webp',
				duration: 8,
				width: 16,
				height: 9
			},
			{ type: 'image', url: 'https://example.com/1.jpg' },
			{
				type: 'video',
				url: 'https://example.com/b.webm',
				poster: 'javascript:x',
				duration: -1,
				loop: 'yes'
			},
			{ type: 'video', url: 'https://example.com/gif.mp4', loop: true },
			{ type: 'video', url: 'data:video/mp4;base64,AAAA' },
			{ type: 'audio', url: 'https://example.com/c.mp3' }
		];
		expect(galleryMedia(value)).toEqual([
			{
				type: 'video',
				url: '/demo/a.mp4',
				poster: '/demo/a.webp',
				duration: 8,
				width: 16,
				height: 9
			},
			{ type: 'image', url: 'https://example.com/1.jpg' },
			{ type: 'video', url: 'https://example.com/b.webm' },
			{ type: 'video', url: 'https://example.com/gif.mp4', loop: true }
		]);
	});

	it('keeps what a stream says of itself, and nothing malformed', () => {
		const media = galleryMedia([
			{
				type: 'video',
				url: '/api/v1/media/x/28_1',
				poster: 'https://example.com/p.jpg',
				stream: true,
				live: true,
				views: 31172.9
			},
			{ type: 'video', url: '/api/v1/media/x/28_2', stream: true, audio: true, views: 0 },
			{ type: 'video', url: '/a.mp4', stream: 'yes', live: 1, audio: null, views: '12' },
			{ type: 'video', url: '/b.mp4', views: -3 },
			// An image is none of these.
			{ type: 'image', url: '/a.png', stream: true, live: true, audio: true, views: 4 }
		] as JsonValue);
		expect(media).toEqual([
			{
				type: 'video',
				url: '/api/v1/media/x/28_1',
				poster: 'https://example.com/p.jpg',
				stream: true,
				live: true,
				views: 31172
			},
			{ type: 'video', url: '/api/v1/media/x/28_2', stream: true, audio: true, views: 0 },
			{ type: 'video', url: '/a.mp4' },
			{ type: 'video', url: '/b.mp4' },
			{ type: 'image', url: '/a.png' }
		]);
	});

	it('keeps whether an image is animated', () => {
		const value: JsonValue = [
			{ url: 'https://example.com/a.webp', animated: true },
			{ url: 'https://example.com/b.gif', animated: false },
			{ url: 'https://example.com/c.gif', animated: 'yes' },
			{ url: 'data:image/apng;base64,AAAA' }
		];
		expect(galleryMedia(value)).toEqual([
			{ type: 'image', url: 'https://example.com/a.webp', animated: true },
			{ type: 'image', url: 'https://example.com/b.gif', animated: false },
			{ type: 'image', url: 'https://example.com/c.gif' },
			{ type: 'image', url: 'data:image/apng;base64,AAAA' }
		]);
	});

	it('keeps whether a picture or a video is explicit, each on its own', () => {
		const value: JsonValue = [
			{ url: 'https://example.com/a.jpg', explicit: true },
			{ url: 'https://example.com/b.jpg' },
			{ type: 'video', url: '/c.mp4', explicit: true },
			{ type: 'video', url: '/d.mp4', explicit: false },
			{ url: 'https://example.com/e.jpg', explicit: 'yes' },
			{ url: 'https://example.com/f.jpg', explicit: 1 }
		];
		expect(galleryMedia(value)).toEqual([
			{ type: 'image', url: 'https://example.com/a.jpg', explicit: true },
			{ type: 'image', url: 'https://example.com/b.jpg' },
			{ type: 'video', url: '/c.mp4', explicit: true },
			{ type: 'video', url: '/d.mp4' },
			{ type: 'image', url: 'https://example.com/e.jpg' },
			{ type: 'image', url: 'https://example.com/f.jpg' }
		]);
	});

	it('returns nothing for non-arrays', () => {
		expect(galleryMedia(undefined)).toEqual([]);
		expect(galleryMedia(null)).toEqual([]);
		expect(galleryMedia({ url: 'https://example.com/1.jpg' })).toEqual([]);
	});

	it(`keeps at most ${MAX_GALLERY_MEDIA} items`, () => {
		const many = Array.from({ length: 30 }, (_, i) => ({ url: `https://example.com/${i}.jpg` }));
		const media = galleryMedia(many);
		expect(media).toHaveLength(MAX_GALLERY_MEDIA);
		expect(media[0]?.url).toBe('https://example.com/0.jpg');
	});
});

describe('revealLabel', () => {
	it('names a blurred tile by what a click does, without its description', () => {
		expect(revealLabel(1, 4)).toBe('Reveal explicit image 2 of 4');
		expect(revealLabel(0, 3, 'video')).toBe('Reveal explicit video 1 of 3');
		expect(revealLabel(0, 1)).toBe('Reveal explicit image');
		expect(revealLabel(0, 1, 'video')).toBe('Reveal explicit video');
	});

	it('names the button that hides an explicit item again', () => {
		expect(hideLabel(1, 4)).toBe('Hide explicit image 2 of 4');
		expect(hideLabel(0, 1, 'video')).toBe('Hide explicit video');
	});
});

describe('imageFormat', () => {
	it('reads the data: type or the extension', () => {
		expect(imageFormat('data:image/GIF;base64,R0lG')).toBe('gif');
		expect(imageFormat('data:image/svg+xml,%3Csvg')).toBe('svg+xml');
		expect(imageFormat('data:text/plain,hi')).toBeUndefined();
		expect(imageFormat('https://example.com/a/b.WebP?x=1.png#c.gif')).toBe('webp');
		expect(imageFormat('/demo/life.gif')).toBe('gif');
		expect(imageFormat('https://example.com/image')).toBeUndefined();
		expect(imageFormat('https://example.com/a.b/')).toBeUndefined();
	});
});

describe('animationBadge', () => {
	it('takes GIFs and APNGs for animated unless told otherwise', () => {
		expect(animationBadge({ url: 'https://example.com/a.gif' })).toBe('GIF');
		expect(animationBadge({ url: 'https://example.com/a.apng' })).toBe('APNG');
		expect(animationBadge({ url: 'data:image/gif;base64,R0lG' })).toBe('GIF');
		expect(animationBadge({ url: 'https://example.com/a.gif', animated: false })).toBeUndefined();
	});

	it('takes other formats for still unless told otherwise', () => {
		for (const url of ['a.png', 'a.webp', 'a.avif', 'a.jpg', 'a']) {
			expect(animationBadge({ url: `https://example.com/${url}` })).toBeUndefined();
		}
		expect(animationBadge({ url: '/demo/a.png', animated: true })).toBe('APNG');
		expect(animationBadge({ url: '/demo/a.webp', animated: true })).toBe('WEBP');
		expect(animationBadge({ url: 'https://example.com/a.avif', animated: true })).toBe('AVIF');
		expect(animationBadge({ url: 'data:image/svg+xml,%3Csvg', animated: true })).toBe('SVG');
	});

	it('calls an animation of unknown format a GIF', () => {
		expect(animationBadge({ url: 'https://example.com/media/123', animated: true })).toBe('GIF');
		expect(animationBadge({ url: 'https://example.com/a.jpg', animated: true })).toBe('GIF');
	});
});

describe('payloadMedia', () => {
	it('reads `media`, else the older `images`', () => {
		const image = { url: 'https://example.com/1.jpg' };
		const video = { type: 'video', url: 'https://example.com/1.mp4' };
		expect(payloadMedia({ media: [video], images: [image] })).toEqual([video]);
		expect(payloadMedia({ images: [image] })).toEqual([{ type: 'image', ...image }]);
		expect(payloadMedia({ body: 'text' })).toEqual([]);
		expect(payloadMedia('text')).toEqual([]);
	});
});

const images = (n: number) => Array.from({ length: n }, () => ({ type: 'image' as const }));
const videos = (n: number) => Array.from({ length: n }, () => ({ type: 'video' as const }));

describe('mediaCount and galleryLabel', () => {
	it('count each kind', () => {
		expect(mediaCount(images(1))).toBe('1 image');
		expect(mediaCount(videos(3))).toBe('3 videos');
		expect(mediaCount([...images(2), ...videos(1)])).toBe('2 images and 1 video');
		expect(galleryLabel(images(1))).toBe('Image');
		expect(galleryLabel(videos(1))).toBe('Video');
		expect(galleryLabel([...videos(2), ...images(1)])).toBe('Gallery of 1 image and 2 videos');
	});

	it('call a video of sound alone audio', () => {
		const audio = { type: 'video' as const, audio: true };
		expect(isAudio(audio)).toBe(true);
		expect(isAudio({ type: 'video' })).toBe(false);
		expect(isAudio({ type: 'image', audio: true })).toBe(false);
		expect(galleryLabel([audio])).toBe('Audio');
		expect(galleryLabel([audio, ...images(1)])).toBe('Gallery of 1 image and 1 video');
	});
});

const format = (count: number) => `${count}`;

describe('viewsLabel', () => {
	it('says how many watched a video, or watch it while it is live', () => {
		expect(viewsLabel({ views: 38627 }, format)).toBe('38627 views');
		expect(viewsLabel({ views: 1 }, format)).toBe('1 view');
		expect(viewsLabel({ views: 0 }, format)).toBe('0 views');
		expect(viewsLabel({ views: 31172, live: true }, format)).toBe('31172 watching');
		expect(viewsLabel({ views: 1, live: true }, format)).toBe('1 watching');
	});

	it('counts listeners of sound alone', () => {
		expect(viewsLabel({ views: 1200, audio: true }, format)).toBe('1200 listeners');
		expect(viewsLabel({ views: 1, audio: true }, format)).toBe('1 listener');
		expect(viewsLabel({ views: 12, audio: true, live: true }, format)).toBe('12 listening');
	});

	it('says nothing without a count, and writes it as asked', () => {
		expect(viewsLabel({}, format)).toBeUndefined();
		expect(viewsLabel({ live: true }, format)).toBeUndefined();
		expect(viewsLabel({ views: 38627 }, () => '38.6K')).toBe('38.6K views');
	});
});

describe('tileTooltip', () => {
	it('counts the hidden images on the "+N" tile instead of describing its image', () => {
		expect(tileTooltip('A dog', images(6))).toBe('6 more images');
		expect(tileTooltip(undefined, images(1))).toBe('1 more image');
		expect(tileTooltip(undefined, videos(2))).toBe('2 more videos');
		expect(tileTooltip(undefined, [...images(2), ...videos(1)])).toBe(
			'3 more: 2 images and 1 video'
		);
	});

	it('describes other tiles, or says nothing', () => {
		expect(tileTooltip('A cat')).toBe('A cat');
		expect(tileTooltip(undefined)).toBe('');
	});
});

describe('tileLabel', () => {
	it('names the position, the alt text and the hidden rest', () => {
		expect(tileLabel(0, 1)).toBe('Image');
		expect(tileLabel(0, 1, 'image', 'A cat')).toBe('Image: A cat');
		expect(tileLabel(1, 4)).toBe('Image 2 of 4');
		expect(tileLabel(1, 4, 'video', 'A clip')).toBe('Video 2 of 4: A clip');
		expect(tileLabel(5, 12, 'image', 'A dog', 6)).toBe('Image 6 of 12: A dog, and 6 more');
		expect(tileLabel(0, 1, 'audio')).toBe('Audio');
		expect(tileLabel(1, 2, 'audio', 'A talk')).toBe('Audio 2 of 2: A talk');
	});
});

describe('formatTime and spokenTime', () => {
	it('format playback times', () => {
		expect(formatTime(0)).toBe('0:00');
		expect(formatTime(8.9)).toBe('0:08');
		expect(formatTime(65)).toBe('1:05');
		expect(formatTime(3723)).toBe('1:02:03');
		expect(formatTime(Number.NaN)).toBe('0:00');
		expect(formatTime(Infinity)).toBe('0:00');
		expect(spokenTime(0)).toBe('0 seconds');
		expect(spokenTime(61)).toBe('1 minute 1 second');
		expect(spokenTime(7325)).toBe('2 hours 2 minutes 5 seconds');
	});
});
