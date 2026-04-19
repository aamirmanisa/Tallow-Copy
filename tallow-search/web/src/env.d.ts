/// <reference types="astro/client" />

interface ImportMetaEnv {
  readonly PUBLIC_MEILI_HOST: string;
  readonly PUBLIC_MEILI_KEY: string;
  readonly PUBLIC_VAPID_KEY: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
