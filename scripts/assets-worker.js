// Cloudflare Worker that serves the image pack from a private R2 bucket to the app only.
//
// The app sends `X-Petit-Client: petit-tracker/<version>` with the download. Requests without it
// (a browser, a hotlink, a crawler) get 404. This keeps casual downloads out; someone who reads
// the app's traffic can still send the header, so treat it as a fence, not a lock.
//
// Setup (Cloudflare dashboard):
//   1. R2 > Create bucket, e.g. `petit-tracker-assets`. Leave public access off.
//      Upload dist-assets/images-v<N>.zip to it (object key `images-v<N>.zip`).
//   2. Workers & Pages > Create Worker, paste this file, deploy.
//   3. Worker > Settings > Bindings > add R2 bucket binding named `ASSETS` to that bucket.
//   4. Pin the URL in the app:
//        node scripts/build-asset-pack.mjs --url https://<worker>.<account>.workers.dev/images-v1.zip
//      then rebuild the app.

const CLIENT = /^petit-tracker\/\d+\.\d+\.\d+/;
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
