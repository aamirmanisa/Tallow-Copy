import assert from "node:assert/strict";
import { assertNoLoginTarget, enforceCrawlPolicy } from "./legal_crawler.mjs";

function robotsFetch(text) {
  return async () => ({
    ok: true,
    async text() {
      return text;
    },
  });
}

async function main() {
  assert.throws(() => assertNoLoginTarget("https://example.com/login"));
  assert.throws(() => assertNoLoginTarget("https://example.com/account/settings"));
  assert.doesNotThrow(() => assertNoLoginTarget("https://example.com/search?q=milk"));

  await assert.rejects(
    enforceCrawlPolicy("https://example.com/private/report", {
      fetchImpl: robotsFetch("User-agent: *\nDisallow: /private\n"),
    })
  );

  await assert.doesNotReject(
    enforceCrawlPolicy("https://example.com/public/item", {
      fetchImpl: robotsFetch("User-agent: *\nDisallow: /private\nAllow: /public\n"),
    })
  );

  console.log("legal_crawler self-test passed");
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
