// Small behaviours for the site: the theme switch, the cookie note and the
// copy buttons. No tracking, no third-party code, no cookies.

(function () {
  "use strict";

  var THEME_KEY = "qd-theme";
  var NOTICE_KEY = "qd-cookie-ok";
  var root = document.documentElement;

  function read(key) {
    try {
      return localStorage.getItem(key);
    } catch (error) {
      return null;
    }
  }

  function save(key, value) {
    try {
      localStorage.setItem(key, value);
    } catch (error) {
      /* A browser with storage turned off still gets the switch for this page. */
    }
  }

  /* Theme */

  function otherTheme() {
    return root.dataset.theme === "dark" ? "light" : "dark";
  }

  function paint() {
    var button = document.querySelector("[data-theme-toggle]");
    if (!button) {
      return;
    }
    var next = otherTheme();
    var word = button.querySelector("[data-theme-label]");
    if (word) {
      word.textContent = next === "dark" ? "Dark" : "Light";
    }
    button.setAttribute("aria-label", "Switch to the " + next + " theme");
    button.setAttribute("title", "Switch to the " + next + " theme");
  }

  function useTheme(theme, animate) {
    if (animate) {
      root.classList.add("theme-anim");
      window.setTimeout(function () {
        root.classList.remove("theme-anim");
      }, 400);
    }
    root.dataset.theme = theme;
    save(THEME_KEY, theme);
    paint();
  }

  paint();

  document.addEventListener("click", function (event) {
    var toggle = event.target.closest("[data-theme-toggle]");
    if (toggle) {
      useTheme(otherTheme(), true);
      return;
    }

    var copy = event.target.closest("[data-copy]");
    if (copy) {
      var target = document.getElementById(copy.getAttribute("data-copy"));
      if (target) {
        copyText(target.textContent.trim(), copy);
      }
    }
  });

  /* Copy to the clipboard, with a fallback for older browsers. */

  function copyText(text, button) {
    var done = function () {
      var older = button.textContent;
      button.textContent = "Copied";
      window.setTimeout(function () {
        button.textContent = older;
      }, 1600);
    };

    if (navigator.clipboard && window.isSecureContext) {
      navigator.clipboard.writeText(text).then(done, function () {
        fallbackCopy(text, done);
      });
      return;
    }
    fallbackCopy(text, done);
  }

  function fallbackCopy(text, done) {
    var area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.appendChild(area);
    area.select();
    try {
      document.execCommand("copy");
      done();
    } catch (error) {
      /* Nothing else to try. The text is on the page to read by hand. */
    }
    document.body.removeChild(area);
  }

  /* The cookie note. It stores only that it was seen, and it says so. */

  if (!read(NOTICE_KEY)) {
    var bar = document.createElement("div");
    bar.className = "cookie";
    bar.setAttribute("role", "region");
    bar.setAttribute("aria-label", "Cookie note");
    bar.innerHTML =
      "<p>This site sets no tracking cookies. It keeps one thing in your browser: " +
      "your theme choice. The button only remembers that you read this note.</p>";
    var ok = document.createElement("button");
    ok.type = "button";
    ok.textContent = "OK";
    ok.addEventListener("click", function () {
      save(NOTICE_KEY, "1");
      bar.remove();
    });
    bar.appendChild(ok);
    document.body.appendChild(bar);
  }
})();
