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

  // The tick box sits INSIDE the card article that carries `hx-get` to the
  // edit dialog, and htmx binds its trigger on that article. A bubble-phase
  // listener here runs AFTER it, so its stopPropagation() comes too late and a
  // tick also opens the dialog over the board. CAPTURE phase, so the click is
  // stopped before htmx sees it — the same reason, and the same third
  // argument, as board-dnd.js's own swallow of a card click. Still click only:
  // Escape has one owner, keyboard.js::closeTopLayer().
  document.addEventListener(
    "click",
    function (event) {
      var scope = form();
      if (!scope) return;
      var tick = event.target.closest('input.issue-tick[name="issue"]');
      if (!tick || !scope.contains(tick)) return;
      // Only the propagation is stopped; the box's own default is untouched,
      // so the tick still toggles. The count is NOT read here: in capture
      // phase the browser has not applied the new `checked` yet, so it is read
      // on the box's own `change` below.
      event.stopPropagation();
    },
    true
  );

  // `change` fires after the browser has applied `checked`, so this is where
  // the counter is honest. It is also not a click or a keydown, so it competes
  // with nothing.
  document.addEventListener("change", function (event) {
    var scope = form();
    if (!scope) return;
    var tick = event.target.closest('input.issue-tick[name="issue"]');
    if (!tick || !scope.contains(tick)) return;
    refreshCount(scope);
  });

  // The toggle is a plain button outside any card, so nothing competes for its
  // click and it stays on the bubble phase.
  document.addEventListener("click", function (event) {
    var scope = form();
    if (!scope) return;
    var toggle = event.target.closest('[data-action="toggle-select-mode"]');
    if (!toggle) return;
    setSelectMode(scope, toggle, toggle.getAttribute("aria-pressed") !== "true");
  });
})();
