import { describe, expect, it } from 'vitest';

import { dataUrlType, dispositionName, downloadName, frameName, imageFrameName } from './download';

describe('dispositionName', () => {
	it('reads plain and encoded file names', () => {
		expect(dispositionName('attachment; filename="cat.jpg"')).toBe('cat.jpg');
		expect(dispositionName('inline; filename=dog.png')).toBe('dog.png');
		expect(dispositionName("attachment; filename=a.jpg; filename*=UTF-8''caf%C3%A9.jpg")).toBe(
			'café.jpg'
		);
	});

	it('drops path parts and gives nothing without a name', () => {
		expect(dispositionName('attachment; filename="../../etc/passwd"')).toBe('....etcpasswd');
		expect(dispositionName('inline')).toBeUndefined();
		expect(dispositionName(null)).toBeUndefined();
	});
});

describe('dataUrlType', () => {
	it('reads the MIME type', () => {
		expect(dataUrlType('data:image/svg+xml,%3Csvg%3E')).toBe('image/svg+xml');
		expect(dataUrlType('data:image/PNG;base64,AAAA')).toBe('image/png');
		expect(dataUrlType('https://example.com/a.png')).toBeUndefined();
	});
});

describe('downloadName', () => {
	it('prefers the server’s name', () => {
		expect(
			downloadName('https://example.com/x', 'image/png', 'image-1', 'attachment; filename="a.png"')
		).toBe('a.png');
	});

	it('uses the URL’s file name, decoded', () => {
		expect(
			downloadName('https://example.com/photos/my%20cat.jpg?w=200', 'image/jpeg', 'image-1')
		).toBe('my cat.jpg');
	});

	it('adds an extension from the type where the name has none', () => {
		expect(downloadName('https://example.com/media/12345', 'image/webp', 'image-1')).toBe(
			'12345.webp'
		);
		expect(downloadName('https://example.com/media/12345', undefined, 'image-1')).toBe('12345');
	});

	it('falls back for data URLs and URLs without a file name', () => {
		expect(downloadName('data:image/svg+xml,%3Csvg%3E', 'image/svg+xml', 'image-3')).toBe(
			'image-3.svg'
		);
		expect(downloadName('https://example.com/', 'image/png', 'image-1')).toBe('image-1.png');
		expect(downloadName('data:image/apng;base64,AAAA', 'image/apng', 'image-2')).toBe(
			'image-2.apng'
		);
		expect(downloadName('https://example.com/%E0%A4%A', 'image/png', 'image-1')).toBe(
			'image-1.png'
		);
	});

	it('names videos and paths on this server', () => {
		expect(downloadName('/demo/aurora.mp4', 'video/mp4', 'video-1')).toBe('aurora.mp4');
		expect(downloadName('https://example.com/v/42', 'video/webm', 'video-2')).toBe('42.webm');
	});
});

describe('frameName', () => {
	it('names a frame after its video and time', () => {
		expect(frameName('https://video.example.com/clips/tide.mp4?tag=1', 'video-1', 83.4567)).toBe(
			'tide-01m23.457s.png'
		);
		expect(frameName('/demo/tide.mp4', 'video-1', 0)).toBe('tide-00m00.000s.png');
	});

	it('falls back to the gallery name', () => {
		expect(frameName('https://example.com/', 'video-2', 5)).toBe('video-2-00m05.000s.png');
	});
});

describe('imageFrameName', () => {
	it('names a frame after its image and number', () => {
		expect(imageFrameName('/demo/life.gif', 'image-3', 11)).toBe('life-frame-12.png');
		expect(imageFrameName('https://example.com/', 'image-3', 0)).toBe('image-3-frame-1.png');
	});
});
