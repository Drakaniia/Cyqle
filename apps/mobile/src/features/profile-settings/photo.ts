/** Only a small, re-encoded square is stored. Original metadata stays out of the profile. */
export async function profilePhoto(file: Blob): Promise<string> {
	if (!['image/jpeg', 'image/png', 'image/webp'].includes(file.type) || file.size > 10_000_000) {
		throw new Error('Unsupported photo');
	}
	const image = await createImageBitmap(file);
	try {
		const side = Math.min(image.width, image.height);
		const canvas = document.createElement('canvas');
		canvas.width = canvas.height = 256;
		const context = canvas.getContext('2d');
		if (!context) throw new Error('Canvas unavailable');
		context.fillStyle = 'white';
		context.fillRect(0, 0, 256, 256);
		context.drawImage(image, (image.width - side) / 2, (image.height - side) / 2, side, side, 0, 0, 256, 256);
		for (const quality of [0.86, 0.7, 0.5]) {
			const jpeg = canvas.toDataURL('image/jpeg', quality);
			const data = jpeg.split(',')[1];
			if (jpeg.startsWith('data:image/jpeg;base64,') && data && data.length <= 65536) return data;
		}
		throw new Error('Photo too large');
	} finally {
		image.close();
	}
}
