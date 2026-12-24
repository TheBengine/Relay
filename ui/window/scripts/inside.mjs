// For the small servers of the tests: the file of an address, never one outside the folder.
import path from 'node:path';

export const inside = (folder, name) => {
	const root = path.resolve(folder), file = path.resolve(root, './' + name);
	return file.startsWith(root + path.sep) ? file : path.join(root, 'not-found');
};
