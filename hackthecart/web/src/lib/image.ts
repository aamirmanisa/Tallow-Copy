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
  (import.meta as any).env?.PUBLIC_IMGPROXY_HOST || '';

/** When true, bypass imgproxy and return raw URLs (dev mode without imgproxy). */
const DEV_PASSTHROUGH = !IMGPROXY_HOST;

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
  // In dev mode without imgproxy, return the original URL directly.
  if (DEV_PASSTHROUGH) return url;

  const encoded = base64UrlEncode(url);
  const prefix = '/insecure';
  return `${IMGPROXY_HOST}${prefix}/resize:fit:${width}:${height}/format:${format}/${encoded}`;
}

export function thumbnail(url: string, size: number = 200): string {
  return proxyImage(url, size, size, 'avif');
}
