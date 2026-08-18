JSON.stringify((() => {
  const items = [];
  const seen = new Set();
  const cards = document.querySelectorAll('[data-qe-id="productCard"], [class*="product-card"], [class*="productCard"], a[href*="product-detail"]');
  cards.forEach(card => {
    try {
      const link = card.tagName === 'A' ? card : card.querySelector('a[href*="product-detail"]');
      if (!link) return;
      const href = link.getAttribute('href');
      if (!href || seen.has(href)) return;
      seen.add(href);
      const nameEl = card.querySelector('[data-qe-id="productTitle"], h2, h3, [class*="title"], [class*="name"]');
      const name = nameEl ? nameEl.textContent.trim().replace(/\n/g, ' ').replace(/\|/g, ' ') : '';
      if (name.length < 3) return;
      const priceEl = card.querySelector('[data-qe-id="productPrice"], [class*="price"]');
      const priceText = priceEl ? priceEl.textContent : '';
      const priceMatch = priceText.match(/\$(\d+\.\d{2})/);
      const price = priceMatch ? priceMatch[1] : '';
      const imgEl = card.querySelector('img[src*="heb"], img[src*="HEB"], img[data-src*="heb"]');
      const img = imgEl ? (imgEl.src || imgEl.dataset.src || '').split('?')[0] : '';
      const snapEl = card.querySelector('[class*="snap" i], [class*="SNAP"], [aria-label*="SNAP"], [alt*="SNAP"]');
      const snap = snapEl ? 'true' : 'false';
      const brandEl = card.querySelector('[class*="brand"]');
      const brand = brandEl ? brandEl.textContent.trim().replace(/\|/g, ' ') : '';
      const sizeEl = card.querySelector('[class*="size"], [class*="unit"]');
      const size = sizeEl ? sizeEl.textContent.trim().replace(/\|/g, ' ') : '';
      items.push(name + '|' + brand + '|' + price + '|' + '' + '|' + size + '|' + img + '|https://www.heb.com' + href + '|' + snap);
    } catch(e) {}
  });
  return items;
})())
