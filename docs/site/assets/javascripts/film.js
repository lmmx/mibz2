// The film's page: a chapter link plays the film from there. Without this script the same links
// go to the chapter's text. Runs on load and on each instant navigation, as bench.js does.
(() => {
  "use strict";
  function init() {
    const film = document.getElementById("film");
    if (!film || film.dataset.ready) return;
    film.dataset.ready = "1";
    const links = [...document.querySelectorAll("a[data-film-time]")];
    const at = a => Number(a.dataset.filmTime);
    for (const a of links) a.addEventListener("click", e => {
      e.preventDefault();
      e.stopPropagation(); // or the theme's instant navigation scrolls to the text, and the film out of view
      film.currentTime = at(a); // before anything has loaded, this is where playback will start
      film.play().catch(() => {});
      film.scrollIntoView({ block: "nearest" });
    });
    film.addEventListener("timeupdate", () => {
      const now = links.filter(a => at(a) <= film.currentTime + 0.05).pop();
      for (const a of links) a === now ? a.setAttribute("aria-current", "true") : a.removeAttribute("aria-current");
    });
  }
  if (window.document$ && typeof window.document$.subscribe === "function") window.document$.subscribe(init);
  else document.addEventListener("DOMContentLoaded", init);
})();
