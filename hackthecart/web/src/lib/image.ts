/**
 * imgproxy URL builder for HackTheCart.
 *
 * Routes retailer images through our imgproxy CDN, which:
 * - Auto-converts to AVIF/WebP (70-90% smaller)
 * - Resizes on the fly
 * - Caches via CDN
 * - Whitelists allowed sources
 */

const IMGPROXY_HOST =
  (import.meta as any).env?.PUBLIC_IMGPROXY_HOST || 'https://img.hackthecart.app';

function base64UrlEncode(input: string): string {
  // Browser-safe base64url
  const b64 = typeof btoa === 'function'
    ? btoa(input)
    : Buffer.from(input, 'utf-8').toString('base64');
  return b64.replace(/\//g, '_').replace(/\+/g, '-').replace(/=/g, '');
}

export function proxyImage(
  url: string,
  width: number = 400,
  height: number = 400,
  format: 'webp' | 'avif' = 'avif'
): string {
  const encoded = base64UrlEncode(url);
  // Note: Signing must happen server-side for security. In production, the
  // backend `/api/v1/sign-image` endpoint returns a signed URL. For
  // client-rendered URLs we currently fall back to the `/insecure/` prefix,
  // which imgproxy honors only when IMGPROXY_KEY/SALT are unset (dev mode).
  // TODO: switch to signed URL via backend for prod.
  const prefix = '/insecure';
  return `${IMGPROXY_HOST}${prefix}/resize:fit:${width}:${height}/format:${format}/${encoded}`;
}

export function thumbnail(url: string, size: number = 200): string {
  return proxyImage(url, size, size, 'avif');
}
