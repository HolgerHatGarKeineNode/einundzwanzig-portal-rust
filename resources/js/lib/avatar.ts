/**
 * The backend keeps Jetstream's ui-avatars.com fallback (`User::profile_photo_url`) for parity in the API, but the
 * portal never loads it: it is a third-party request, and its indigo initials (2.37:1) are off the palette. Such a
 * URL counts as no photo, so the caller's own fallback shows (the identity plate or Flux's zinc initials).
 */
export function ownPhoto(url: string | null | undefined): string | undefined {
    if (!url) {
        return undefined;
    }
    try {
        return new URL(url, 'http://localhost').hostname === 'ui-avatars.com' ? undefined : url;
    } catch {
        return url;
    }
}
