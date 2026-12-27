const fichiers = ["./", "./index.html", "./manifest.webmanifest", "./icone-192.png", "./icone-512.png"];
const prefixe = self.registration.scope + "#html2-";
const cacheActuel = prefixe + "VERSION";
self.addEventListener("install", event => event.waitUntil(
  caches.open(cacheActuel).then(cache => cache.addAll(fichiers)).then(() => self.skipWaiting())
));
self.addEventListener("activate", event => event.waitUntil(
  caches.keys().then(keys => Promise.all(keys.filter(k => k.startsWith(prefixe) && k !== cacheActuel)
    .map(k => caches.delete(k)))).then(() => self.clients.claim())
));
self.addEventListener("fetch", event => {
  if (event.request.method !== "GET" || !event.request.url.startsWith(self.registration.scope)) return;
  event.respondWith(caches.open(cacheActuel).then(async cache =>
    (await cache.match(event.request, {ignoreSearch:true})) || fetch(event.request)));
});
