// bulk-move-issues — select mode on the board.
//
// Click only. Escape has ONE owner in this app, keyboard.js::closeTopLayer(),
// so no board module registers a keydown listener (BR-4, enforced by
// `cargo xtask check-arch`). Nothing here stores the selection: the checkbox
// `checked` attribute IS the state and the counter is derived from it, so the
// out-of-band #board-columns refresh cannot desync anything.
//
// The server renders the form, the tick boxes and the counter already — hidden
// boxes and "0 selected" — so the move is reachable with this file absent or
// blocked; this only reveals the boxes and keeps the counter honest.
(function () {
  "use strict";

  var SELECTED_COUNT = "[data-move-selected-count]";

  function form() {
    return document.querySelector("[data-board-move]");
  }

  function ticks(scope) {
    return Array.prototype.slice.call(
      scope.querySelectorAll('input.issue-tick[name="issue"]')
    );
  }

  function refreshCount(scope) {
    var counter = scope.querySelector(SELECTED_COUNT);
    if (!counter) return;
    var selected = ticks(scope).filter(function (tick) {
      return tick.checked;
    }).length;
    counter.textContent = selected + " selected";
  }

  function setSelectMode(scope, toggle, on) {
    toggle.setAttribute("aria-pressed", on ? "true" : "false");
    ticks(scope).forEach(function (tick) {
      if (on) {
        tick.removeAttribute("hidden");
      } else {
        tick.setAttribute("hidden", "");
        // Leaving select mode drops the selection, so the counter and the
        // boxes can never disagree with what the form would submit.
        tick.checked = false;
      }
    });
    refreshCount(scope);
  }

  document.addEventListener("click", function (event) {
    var scope = form();
    if (!scope) return;

    var toggle = event.target.closest('[data-action="toggle-select-mode"]');
    if (toggle) {
      setSelectMode(scope, toggle, toggle.getAttribute("aria-pressed") !== "true");
      return;
    }

    var tick = event.target.closest('input.issue-tick[name="issue"]');
    if (tick && scope.contains(tick)) {
      // The whole card opens the quick-edit dialog; a tick is a tick.
      event.stopPropagation();
      refreshCount(scope);
    }
  });
})();
