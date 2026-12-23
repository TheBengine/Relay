// The same as `address` of src/lib.rs, with the source's own readers.
import {stripOwnAttachmentSignature} from '@app/features/channel/components/pickers/gif/FavoriteGifTypes';
import {deriveDefaultNameFromEmbedMedia} from '@app/features/expressions/utils/FavoriteMemeUtils';
import * as Slug from '@app/features/expressions/utils/GifSlugUtils';
import * as Klipy from '@app/features/expressions/utils/KlipyUtils';
import * as Tenor from '@app/features/expressions/utils/TenorUtils';
import * as Api from '@app/features/messaging/utils/ApiAttachmentUrl';
import {attachmentUrlMayNeedRefresh} from '@app/features/messaging/utils/AttachmentCdnUrl';

const i18n = {_: (d: any) => d.message} as any;
const share = (provider: string, url: string) => [
	Slug.resolveShareId(provider, {id: 'id', slug: url}),
	Slug.resolveShareId(provider, {id: '', url}),
	Slug.resolveShareUrl(provider, {url}),
	Slug.buildShareUrl(provider, url),
];
export const address = (url: string) =>
	JSON.stringify([
		Klipy.extractKlipySlug(url),
		Klipy.parseTitleFromUrl(url),
		Tenor.extractTenorSlugId(url),
		Slug.isProviderPageUrl(url),
		Slug.isUsableMediaSource(url),
		share('klipy', url),
		share('tenor', url),
		share('other', url),
		stripOwnAttachmentSignature(url),
		deriveDefaultNameFromEmbedMedia(i18n, {url} as any),
		Api.isApiAttachmentUrl(url),
		Api.apiAttachmentRequestPath(url),
		Api.apiAttachmentFileKey(url),
		Api.readAttachmentToken(url),
		Api.withAttachmentToken(url, 'a b'),
		attachmentUrlMayNeedRefresh(url, 1.7e12),
	]);
