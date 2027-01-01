// Cloudflare Worker that serves the image pack from a private R2 bucket to the app only.
//
// The app sends `X-Petit-Client: petitlens/<version>` with the download. Requests without it
// (a browser, a hotlink, a crawler) get 404. This keeps casual downloads out; someone who reads
// the app's traffic can still send the header, so treat it as a fence, not a lock.
//
// Deployed with scripts/wrangler.toml (bucket `petitlens-assets`, binding `ASSETS`):
//   npx wrangler r2 object put petitlens-assets/images-v<N>.zip --file dist-assets/images-v<N>.zip --remote
//   npx wrangler deploy --config scripts/wrangler.toml
// Then pin the URL and rebuild the app:
//   node scripts/build-asset-pack.mjs --url https://petitlens-assets.petitlens.workers.dev/images-v<N>.zip

const CLIENT = /^petitlens\/\d+\.\d+\.\d+/;
const PACK = /^images-v\d+\.zip$/;

export default {
  async fetch(request, env) {
    if (request.method !== "GET" && request.method !== "HEAD") {
      return new Response("Method not allowed", { status: 405, headers: { Allow: "GET, HEAD" } });
    }
    const client = request.headers.get("X-Petit-Client") ?? "";
    const key = new URL(request.url).pathname.slice(1);
    if (!CLIENT.test(client) || !PACK.test(key)) {
      return new Response("Not found", { status: 404 });
    }
    const object = await env.ASSETS.get(key);
    if (!object) {
      return new Response("Not found", { status: 404 });
    }
    const headers = new Headers({
      "Content-Type": "application/zip",
      "Content-Length": String(object.size),
      // A pack never changes under the same name: a new image set gets a new version.
      "Cache-Control": "public, max-age=31536000, immutable",
      ETag: object.httpEtag,
    });
    return new Response(request.method === "HEAD" ? null : object.body, { headers });
  },
};
