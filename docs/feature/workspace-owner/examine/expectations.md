# Workspace owner — fixed public expectations (pre-implementation)

Source of truth: the six public promises of the Feature "workspace-owner".
Written before any acceptance test or product code exists. No runtime evidence
yet; absent runtime evidence is expected at this stage.

Vocabulary used below:
- "integrations page" = the workspace integrations page an admin opens. Its exact
  path is not published in the promises. At final EXAMINE I read the path from
  the probe's own navigation (`browser <viewer> go <workspace page> look`) and
  then use `get`/`post` on that path. I do not invent a path now.
- "owner page" = the "Workspace owner" page the "Change" link opens.
- Fixture states and viewers are the ones `examine-foundry states` and
  `examine-foundry viewers` print (see "Probe surface" below). Canzan Labs has
  two workspace admins, Priya and Tomás, and one plain member, Lena.

Each row is fixed. A fixed row is not rewritten later. If a row is wrong after
craft, it is corrected explicitly as `expectation_defect`, never silently
dropped or reworded.

| Field | Meaning |
|---|---|
| Promise | The supplied public promise the row comes from (1..6) |
| Stimulus | What a user does at a public port |
| Expected observation | What the user sees |
| How observed | The probe verbs I will run at final EXAMINE |
| Lacuna | What an oracle of this promise does not see, from the user's view |
| Flags | `--blocking no` = advisory, `--isolated yes` = must run apart |

---

## Promise 1 — every workspace has exactly one owner, the first admin

### E1 — The upgrade gives an existing workspace an owner
- Promise: 1
- Stimulus: An admin opens the workspace integrations page of a workspace that
  existed before the upgrade.
- Expected observation: The page names exactly one owner of that workspace. No
  workspace is left without an owner by the upgrade.
- How observed: `start slack-connected --before`, then `upgrade`, then
  `get Priya <integrations path>`; also `get Priya <workspace members page>` to
  read who is an admin. With `start slack-connected-three --before` + `upgrade`
  I repeat it for Ops Guild (`get Omar ...`) and Reading Club (`get Rosa ...`),
  so more than one upgraded workspace is covered.
- Lacuna: The user cannot see the stored row, only the rendered name. A page
  that names an owner does not prove that the database holds one owner, nor that
  a workspace with no admin at all was handled.
- Flags: blocking

### E2 — The owner is the admin who joined first
- Promise: 1
- Stimulus: As E1, on a workspace whose admins joined in a known order.
- Expected observation: The named owner is the admin who joined that workspace
  first, not a later admin.
- How observed: `start slack-connected --before` + `upgrade`, then
  `get Priya <integrations path>`; the owner line must name Priya (the admin who
  made and first joined Canzan Labs), not Tomás.
- Lacuna: In every supplied fixture the first admin is also the workspace
  creator and, for Canzan Labs, the instance admin. A passing observation cannot
  tell "first admin" apart from "creator", "instance admin" or "lowest id". The
  user has no public view of join dates, so the rule itself stays unobservable;
  only its output is observable.
- Flags: blocking

### E3 — A new workspace's first admin is its owner
- Promise: 1
- Stimulus: An instance admin makes a new workspace; then an admin of that new
  workspace opens its integrations page.
- Expected observation: The page names the new workspace's first admin as its
  owner, immediately, with no further step.
- How observed: `start slack-app-saved`, `post Priya admin/instance/workspaces
  ...` to make a workspace (fields read from the form with
  `browser Priya go admin/instance/workspaces look`), then
  `get <that admin> <new integrations path>`.
- Lacuna: Who counts as the "first admin" of a workspace that one person makes
  for another is not settled by the promises (see Ambiguities A1). The
  observation shows a name; it does not show which rule produced it.
- Flags: blocking

### E4 — The owner is always an admin
- Promise: 1
- Stimulus: An admin opens the workspace members page and the integrations page
  of the same workspace.
- Expected observation: The person named as owner is listed as an admin of that
  workspace, in every state examined.
- How observed: For each state in E1 and E3, `get <admin> <members page>` and
  `get <admin> <integrations path>` and compare the two names.
- Lacuna: This is a sample over the fixtures I can start. Finite public
  observations cannot prove the invariant holds for every workspace, nor that no
  unobserved path makes a plain member the owner.
- Flags: blocking

---

## Promise 2 — the owner line, the Change link, and who may see the page

### E5 — The owner line reads "<owner name> owns <workspace name>."
- Promise: 2
- Stimulus: A workspace admin opens the workspace integrations page.
- Expected observation: The page shows the line "Priya Raman owns Canzan Labs."
  — the owner's name, then " owns ", then the workspace name, then a full stop.
- How observed: `start slack-connected`, `get Priya <integrations path>` and
  `browser Priya go <integrations path> look` to see the rendered line.
- Lacuna: The exact string is checked, not the layout, the reading order, or
  whether the line is noticeable on the page.
- Flags: blocking

### E6 — A "Change" link opens the Workspace owner page
- Promise: 2
- Stimulus: The admin follows the "Change" link beside the owner line.
- Expected observation: A page titled "Workspace owner" opens and names the
  current owner.
- How observed: `browser Priya go <integrations path> click Change look`, then
  `get Priya <owner page path>` for the response body.
- Lacuna: The link target path is not published, so the oracle fixes whatever
  path the product chose. A changed path later is invisible to the user but
  would silently move this row's subject.
- Flags: blocking

### E7 — A non-admin cannot reach the Workspace owner page
- Promise: 2
- Stimulus: A workspace member who is not an admin opens the Workspace owner
  page directly; a signed-out visitor does the same.
- Expected observation: Each gets "not found" — the same answer as for a page
  that does not exist, not a "forbidden" page and not the owner page.
- How observed: `start slack-connected`, then `get Lena <owner page path>` and
  `get signed-out <owner page path>`; also `get Lena <integrations path>` to see
  whether the owner line and Change link are absent for a member.
- Lacuna: Whether a member also fails to see the line on the integrations page
  is not stated by the promise, only the page. Also, "not found" as rendered
  text does not show the HTTP status a user's browser receives.
- Flags: blocking

---

## Promise 3 — making another admin the owner

### E8 — "Make owner" moves ownership to another admin
- Promise: 3
- Stimulus: An admin opens the Workspace owner page and presses "Make owner" on
  another admin of the workspace.
- Expected observation: After the press, the page names that other admin as the
  owner; the integrations page then reads "<new owner name> owns <workspace
  name>." for every admin.
- How observed: `start slack-connected`,
  `browser Priya go <owner page path> click "Make owner" look`, then
  `get Priya <integrations path>` and `get Tomás <integrations path>`.
- Lacuna: The oracle sees the page after the press. It does not see whether the
  former owner keeps any residual power, nor what other users saw during the
  change.
- Flags: blocking

### E9 — Any admin may change the owner, not only the owner or an instance admin
- Promise: 3
- Stimulus: Tomás, a workspace admin who is not an instance admin and not the
  current owner, presses "Make owner" on himself or on another admin.
- Expected observation: The change succeeds and the page names the new owner.
  Tomás is not refused for being a non-owner or a non-instance-admin.
- How observed: `start slack-connected`,
  `browser Tomás go <owner page path> click "Make owner" look`, then
  `get Tomás <integrations path>`.
- Lacuna: Only one non-instance-admin viewer exists in the fixtures. The row
  cannot show the behaviour for an instance admin who is not a workspace member.
- Flags: blocking

### E10 — A target who is not an admin is refused
- Promise: 3
- Stimulus: An admin tries to make a plain member (Lena) the owner, by posting
  the owner-change form with that member as the target.
- Expected observation: The refusal "Only a workspace admin can own the
  workspace." is shown, and the owner is unchanged.
- How observed: `start slack-connected`,
  `post Priya <owner page path> <target field>=<Lena's identifier>` (field name
  read with `browser Priya go <owner page path> look`), then
  `get Priya <integrations path>` to confirm the owner line is unchanged.
- Lacuna: The page may not offer a member as a pressable choice at all, so this
  row may only be reachable by posting the form by hand. That is still a public
  port, but it does not show what a user would do through the rendered page.
- Flags: blocking

---

## Promise 4 — the owner cannot be demoted or removed

### E11 — Demoting the owner to member is refused and changes nothing
- Promise: 4
- Stimulus: An admin changes the owner's workspace role to "member" on the
  workspace members page.
- Expected observation: The refusal "<name> owns this workspace. Make another
  admin the owner first." is shown; after a reload the owner is still an admin
  and still the owner.
- How observed: `start slack-connected`,
  `post Tomás <members page> <role field>=member <member field>=<Priya>`, read
  the response, then `get Tomás <members page>` and
  `get Tomás <integrations path>` to confirm nothing changed.
- Lacuna: "Nothing changes" is observed as two pages that look the same. A
  partial write that the pages do not render would not be seen.
- Flags: blocking

### E12 — Removing the owner from the workspace is refused and changes nothing
- Promise: 4
- Stimulus: An admin removes the owner from the workspace on the members page.
- Expected observation: The same refusal "<name> owns this workspace. Make
  another admin the owner first."; the owner is still a member of the workspace
  afterwards.
- How observed: `start slack-connected`,
  `post Tomás <members page remove path> <member field>=<Priya>`, then
  `get Tomás <members page>`.
- Lacuna: Removal may also be possible from an instance-level page; this row
  only covers the workspace page the promise names.
- Flags: blocking

### E13 — For a sole admin who owns the workspace, the "last admin" refusal comes first
- Promise: 4
- Stimulus: In a workspace with exactly one admin, who is also the owner, that
  admin is demoted or removed.
- Expected observation: The existing "last admin" refusal is shown, not the
  owner refusal. The user sees one refusal, the last-admin one.
- How observed: `start slack-connected-three` (Ops Guild has Omar as its only
  admin, Reading Club has Rosa), then `post Omar <Ops Guild members page>
  <role field>=member <member field>=<Omar>` and read the response text.
- Lacuna: The exact wording of the existing "last admin" refusal is not supplied
  in the promises, so I can only check that the message is the last-admin one and
  not the owner one. Which message a user "should" prefer is a product choice the
  oracle cannot judge.
- Flags: blocking

---

## Promise 5 — the operator command line

> No probe verb runs `foundry doctor` today (see "Missing probe surface").
> These rows stay fixed. Without a CLI verb their final verdict is
> `indeterminate` / `observation_gap`, owned by evidence capture, not a product
> failure.

### E14 — `set-owner` changes the owner and reports it
- Promise: 5
- Stimulus: The operator runs
  `foundry doctor set-owner --workspace <id|name> --email <addr>` for an admin
  who is not the current owner.
- Expected observation: The command prints `owner: <email>` and then
  `status: owner-changed`, and exits zero. The workspace integrations page then
  names that person as the owner.
- How observed: a probe CLI verb (requested below), then
  `get Priya <integrations path>` for the page effect.
- Lacuna: The promise does not say whether `--workspace` accepts an ambiguous
  name, nor the order of the two lines against any other output. Exit code zero
  is assumed from "non-zero exit" being named only for the refusal.
- Flags: blocking

### E15 — `set-owner` on the current owner reports `status: unchanged`
- Promise: 5
- Stimulus: The operator runs the same command naming the person who already
  owns the workspace.
- Expected observation: `owner: <email>` then `status: unchanged`; the owner is
  the same afterwards.
- How observed: a probe CLI verb, then `get Priya <integrations path>`.
- Lacuna: The exit code for `unchanged` is not stated (Ambiguity A3).
- Flags: blocking

### E16 — `set-owner` on a non-admin is refused
- Promise: 5
- Stimulus: The operator names a workspace member who is not an admin.
- Expected observation: `status: refused-not-admin`, a non-zero exit code, and
  the owner is unchanged.
- How observed: a probe CLI verb capturing stdout, stderr and the exit status,
  then `get Priya <integrations path>`.
- Lacuna: Whether `owner:` is still printed for a refusal is not stated.
- Flags: blocking

### E17 — `foundry doctor` user listings show `workspace-owner: true|false`
- Promise: 5
- Stimulus: The operator runs the `foundry doctor` user listing.
- Expected observation: Each listed workspace membership shows
  `workspace-owner: true` or `workspace-owner: false` next to its existing
  `workspace-role:` line, `true` for exactly one admin per workspace.
- How observed: a probe CLI verb capturing stdout.
- Lacuna: "Next to" is a layout claim. The oracle can see that both keys appear
  for the same membership; it cannot judge readability.
- Flags: blocking

### E18 — `foundry doctor set-role` refuses to demote the owner
- Promise: 5
- Stimulus: The operator demotes the owner with `foundry doctor set-role`.
- Expected observation: The command refuses, and the owner keeps the admin role.
- How observed: a probe CLI verb capturing stdout, stderr and exit status, then
  `get Priya <members page>`.
- Lacuna: No status token or message text is supplied for this refusal, so the
  oracle can only require a refusal plus an unchanged role, not an exact string
  (Ambiguity A4).
- Flags: blocking

---

## Promise 6 — two admins changing the owner at once

### E19 — Simultaneous owner changes leave exactly one owner
- Promise: 6
- Stimulus: Two admins submit an owner change for the same workspace at the same
  moment, from two sessions.
- Expected observation: Afterwards the workspace integrations page names exactly
  one owner, for every admin and on every replica. It never names none and never
  names two.
- How observed: `start slack-connected --replicas 2`, then two probe `post`
  calls started together, one without `--replica` and one with `--replica 2`,
  each naming a different new owner; then `get Priya <integrations path>` and
  `get Priya --replica 2 <integrations path>` and the members page.
- Lacuna: A shell cannot place two requests in the same instant, and a public
  page cannot show the interleaving. A clean result may mean the two writes did
  not actually overlap. This row can reject on a bad outcome; it cannot establish
  the safety property. The property belongs to the Quint model and the property
  tests, which are not public evidence.
- Flags: blocking, `--isolated yes` (the two concurrent posts must not run
  beside other rows' posts on the same state)

---

## Ambiguities and things not publicly observable

- A1 — "First admin" of a workspace one person makes for another. The fixtures
  say "Priya made the workspaces Ops Guild (admin Omar)". It is not stated
  whether the creator or the named admin is the first admin, and so the owner.
  E3 fixes the observable output, not the rule.
- A2 — Join order is not shown anywhere a user can see. E2 can only check the
  resulting name, so "the admin who joined it first" cannot be falsified from
  public pages alone in a fixture where only one plausible answer exists.
- A3 — Exit code for `status: unchanged` is not stated. Assumed zero.
- A4 — The refusal text and exit code for `foundry doctor set-role` on the owner
  are not stated; neither is the existing "last admin" refusal wording used by
  E13.
- A5 — HTTP status codes are not user words. E7 fixes the visible "not found"
  text, not a 404.
- A6 — Not publicly observable at all: the single-owner database invariant, the
  absence of a second owner row, the Quint model, the property tests, and any
  claim that no unobserved code path can break the invariant. These belong to
  candidate review, not to EXAMINE.
- A7 — New requirement, not in the supplied promises: nothing says what the
  owner line shows while a workspace has no admin, or what happens to ownership
  when the owner's account is disabled at instance level. Flagged, not examined.

---

## Probe surface

`.nwave/examine.json` declares one command, `scripts/examine-foundry`.

### `examine-foundry --help` (real output)

```
usage: examine-foundry start <state> [--before] [--replicas 2]
       examine-foundry upgrade
       examine-foundry get [--replica 2] <viewer> <path>
       examine-foundry post [--replica 2] <viewer> <path> [key=value ...]
       examine-foundry post-file [--replica 2] <viewer> <path> <name>=@<file> [key=value ...]
           a multipart upload with the x-csrf-token header the app requires, as the page's form sends it
           such as: post-file Lena team/backend/project/identity-platform/issues/1/attachments file=@notes.txt
       examine-foundry slack-info
       examine-foundry slack-event [--replica 2] <planted|rotated|none|SECRET> [url-verification | app-uninstalled <Slack workspace>]
       examine-foundry slack-posting <answering|not-answering|slow-down>
       examine-foundry time-passes <N>m | <N>h
       examine-foundry mail
       examine-foundry rotate-secrets
       examine-foundry new-issue [--replica 2] <viewer> <team>/<project> <title>
       examine-foundry browser <viewer> [--width px] [--height px] [--phone] [--js off] [--slow N] [--fresh] <step>...
           steps: go <path> | reload | watch-go <path> | watch-reload | look | key <Tab|Shift+Tab|Enter|Space|Escape> | tab-order <N> | click <name> | hover <name> | sign-in | width <px>
                  | click-card <issue key> | choose <list name> <option> | board | shot <name> | scroll <bottom|top> | style <css selector>
       examine-foundry shots <dir>
       examine-foundry gate [--file <repo path> <your file>]...
       examine-foundry suite <tag> [--file <repo path> <your file>]...
           a --file replaces crates/foundry-app/templates/base.html or a file under crates/foundry-app/static/
           gate takes seconds; suite takes about 8 minutes, so give its call a 10-minute limit
           such as: suite us-cts-04 --file crates/foundry-app/templates/base.html my-head.html
           (us-cts-04 holds the scenario that reads the served head, A chosen dark screen never flashes light)
       examine-foundry stop
       examine-foundry states | viewers
Write each path without its leading slash: admin/instance/integrations, not /admin/instance/integrations.
```

### Verbs this Feature needs, and what they give

| Verb | Use here |
|---|---|
| `start <state> [--before]` | E1, E2 need `--before` plus `upgrade` to see the upgrade effect |
| `upgrade` | E1, E2 |
| `get <viewer> <path>` | every page observation, and the "not found" of E7 |
| `post <viewer> <path> k=v` | E3, E10, E11, E12, E13, E19 |
| `browser <viewer> go/click/look` | E5, E6, E8, E9, and to read each form's real path and field names |
| `start --replicas 2`, `get/post --replica 2` | E19 |
| `states`, `viewers` | fixture and viewer discovery (output below) |

### States and viewers already offered

Viewers: Priya (instance admin and Canzan Labs admin), Tomás (Canzan Labs admin,
not an instance admin), Lena (Canzan Labs member), Omar (sole admin of Ops
Guild), Rosa (sole admin of Reading Club), Kai (Canzan Labs member and second
instance admin), signed-out.

States used by these rows:
- `slack-connected` — Canzan Labs with two admins (Priya, Tomás) and a member
  (Lena). Covers E5..E12 and E19.
- `slack-connected-three` — adds Ops Guild (only admin Omar) and Reading Club
  (only admin Rosa). Covers E13 and the multi-workspace part of E1.
- `slack-app-saved` — a clean instance for making a new workspace in E3.
- `slack-app-awaiting-confirm` — Kai is a member and a second instance admin;
  useful to separate instance admin from workspace admin in E9.

### Missing probe surface

1. **No CLI verb.** Nothing in the probe runs `foundry doctor`. Promise 5
   (E14..E18) cannot be observed at all today. Needed:
   `examine-foundry doctor <args...>` against the running fixture, printing
   stdout, stderr and the exit status separately. Without it, E14..E18 close as
   `indeterminate` / `observation_gap`, owner: evidence capture.
2. **No state with two admins where the first admin is not the creator and not
   the instance admin.** E2 cannot tell "first admin" from "creator" or
   "instance admin". Needed: a state where a workspace's admins joined in a known
   order and the first one is neither the creator nor an instance admin.
3. **No state with a plain member as the owner-change target in the rendered
   page.** E10 may need a hand-posted form. A state note saying whether members
   appear on the Workspace owner page would make the row observable through the
   page.
4. **No simultaneity control.** E19 relies on two shell-parallel posts across two
   replicas. A probe verb that releases two prepared requests together, or a
   barrier, would make the row more than a smoke check. Stated as a limitation,
   not as a product requirement.
