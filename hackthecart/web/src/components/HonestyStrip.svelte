<!--
  HonestyStrip — fixed footer on every SERP page proving HackTheCart never
  personalizes prices. Spec: W4-T5 of the v1 search engine plan.

  The "We never personalize prices" promise is the brand-level differentiator
  that slotted in after the Instacart AI-pricing scandal (Dec 2025). The link
  points at the public /honesty-audit.json endpoint (route W3-T9) which any
  visitor can fetch and verify.
-->
<script lang="ts">
  interface Props {
    /** Locale for the strip text. Defaults to 'en'. */
    locale?: 'en' | 'es';
    /** Absolute or relative URL to the audit endpoint. */
    auditHref?: string;
  }

  let { locale = 'en', auditHref = '/honesty-audit.json' }: Props = $props();

  const copy = {
    en: {
      text: 'We never personalize prices. Every user sees the same results.',
      link: 'Verify the audit log →',
      snap: 'SNAP/EBT: As of April 1, 2026, Texas restricts EBT purchases of candy and sweetened drinks (SB 379). Eligibility shown for informational purposes — verify at checkout.',
    },
    es: {
      text: 'Nunca personalizamos precios. Todos los usuarios ven los mismos resultados.',
      link: 'Verifica el registro de auditoría →',
      snap: 'SNAP/EBT: A partir del 1 de abril de 2026, Texas restringe compras con EBT de dulces y bebidas azucaradas (SB 379). Elegibilidad mostrada solo como referencia — verifique al pagar.',
    },
  } as const;

  const msg = $derived(copy[locale]);
</script>

<aside
  class="honesty-strip"
  role="complementary"
  aria-label="Price honesty commitment"
>
  <span class="honesty-text">{msg.text}</span>
  <a class="honesty-link" href={auditHref} rel="noopener">
    {msg.link}
  </a>
  <span class="honesty-snap-note">{msg.snap}</span>
</aside>

<style>
  .honesty-strip {
    position: sticky;
    bottom: 0;
    z-index: 40;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 0.75rem;
    padding: 0.75rem 1rem;
    background: #f8fafc;
    border-top: 1px solid #e2e8f0;
    font-size: 0.875rem;
    color: #0f172a;
  }
  .honesty-text {
    font-weight: 500;
  }
  .honesty-link {
    color: #0369a1;
    text-decoration: underline;
    text-decoration-thickness: 1px;
    text-underline-offset: 3px;
  }
  .honesty-link:hover {
    color: #0c4a6e;
  }
  .honesty-snap-note {
    display: block;
    width: 100%;
    text-align: center;
    font-size: 0.75rem;
    color: #64748b;
    margin-top: 0.25rem;
  }
  @media (prefers-color-scheme: dark) {
    .honesty-strip {
      background: #0f172a;
      border-top-color: #1e293b;
      color: #e2e8f0;
    }
    .honesty-link {
      color: #38bdf8;
    }
    .honesty-link:hover {
      color: #7dd3fc;
    }
  }
</style>
