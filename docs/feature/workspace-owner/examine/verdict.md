# Workspace owner — final EXAMINE verdict (source-blind, public ports only)

Probe: `scripts/examine-foundry` only. Public surfaces found by navigation:
integrations page `/workspace/integrations`, owner page `/workspace/owner`
(target of the "Change" link), the unlinked door `POST /workspace/members/remove`,
and the operator CLI `foundry doctor`.
Vocabulary reconciliation (DESIGN answers A3/A4): the CLI statuses are
`owner-changed`, `owner-unchanged`, `not-an-admin` (exit 4), read where
expectations.md writes `unchanged` and `refused-not-admin`.

| Row | Verdict | Class (if unmet) |
|---|---|---|
| E1 | pass | — |
| E2 | pass | — |
| E3 | pass | — |
| E4 | pass | — |
| E5 | pass | — |
| E6 | pass | — |
| E7 | unmet | expectation_defect (owner: examiner) — product follows the published rule |
| E8 | pass | — |
| E9 | pass | — |
| E10 | pass | — |
| E11 | pass (operator port only) | — |
| E12 | pass | — |
| E13 | pass (operator port only) | — |
| E14 | pass | — |
| E15 | pass | — |
| E16 | pass | — |
| E17 | pass | — |
| E18 | pass | — |
| E19 | pass (bounded) | — |

---

## E1 — the upgrade gives an existing workspace an owner — pass

- `examine-foundry start two-admins --before` then `get Omar workspace/integrations`
  (before the upgrade): `Integrations / Slack / Slack is not set up on this
  Foundry yet` — no owner line at all.
- `examine-foundry upgrade`, then `get Omar workspace/integrations`:
  `Omar Haddad owns Ops Guild. Change`; `get Priya workspace/integrations`:
  `Priya Raman owns Canzan Labs. Change`. Two upgraded workspaces, one owner each.
- `doctor list-users --workspace "<name>"` for Canzan Labs, Ops Guild and
  Growth Lab: each listing holds exactly one `workspace-owner: true`
  (`grep -c` = 1 per workspace). `doctor list-workspaces` names no fourth
  workspace, so the failed provision of E3 left no ownerless workspace behind.
- Limitation: the stored row is not visible; a page naming an owner, plus the
  operator listing, is all a user can see. A workspace with no admin was not
  examined (no such fixture).

## E2 — the owner is the admin who joined first — pass

- `examine-foundry start two-admins --before` + `upgrade`, then
  `get Omar workspace/integrations` and `get Rosa workspace/integrations`:
  both read `Omar Haddad owns Ops Guild. Change`.
- In that state Omar is the earliest admin by membership date, Rosa the later
  admin, Priya (an instance admin) made the workspace and is not a member.
  The named owner is Omar, so "creator" and "instance admin" are excluded as the
  rule that produced the name.
- Limitation (A2 stands): join dates are not public, and ids are time-ordered,
  so "lowest id" is not excluded as an equivalent explanation.

## E3 — a new workspace's first admin is its owner — pass

- `post Priya admin/instance/workspaces name="Growth Lab" email=nadia.shah@example.org`
  -> `Workspace provisioned / New workspace: Growth Lab (id: 01a29fbd-…) /
  First admin: nadia.shah@example.org`.
- `doctor list-users --workspace "Growth Lab"` immediately after, with no
  further step: `user-email: nadia.shah@example.org / workspace-role: admin /
  workspace-owner: true`.
- Limitation: the new workspace's rendered integrations page was not observed —
  no fixture viewer can sign in as its first admin (she holds a pending invite).
  The ownership fact is observed on the operator port only.
- Separate observation, outside E1..E19 (new expectation, owner: candidate
  review): `post Priya admin/instance/workspaces name="Growth Lab"
  email=rosa.lind@example.org`, where Rosa already belongs to another workspace,
  answers `HTTP/1.1 500 Internal Server Error` / `internal error`, not a refusal.
  No workspace was left behind by it.

## E4 — the owner is always an admin — pass

- `doctor list-users --workspace "Canzan Labs" | "Ops Guild" | "Growth Lab"`:
  the one `workspace-owner: true` membership in each carries
  `workspace-role: admin` (Priya, Omar, Nadia); every `workspace-owner: false`
  membership is a member or a non-owning admin.
- Cross-checked against the rendered pages of E1/E5.
- Limitation: a sample over the fixtures that can be started; finite public
  observation cannot establish the invariant globally (A6, candidate review).

## E5 — the owner line reads "<owner name> owns <workspace name>." — pass

- `examine-foundry get Priya workspace/integrations`:
  `Priya Raman owns Canzan Labs. Change`, directly under the `Integrations`
  heading. Same string in `get Tomás workspace/integrations` and, for other
  workspaces, `Omar Haddad owns Ops Guild.`
- `browser Priya go workspace/integrations look`: the "Change" link is painted
  and clickable at 567,98.
- Limitation: the string is checked, not layout or prominence.

## E6 — a "Change" link opens the Workspace owner page — pass

- `browser Priya go workspace/integrations click Change look`:
  `clicked link "Change" at 567,98 / the page changed: /workspace/owner`.
- `get Priya workspace/owner`: `title: Workspace owner`, body
  `Workspace owner / Priya Raman owns Canzan Labs. / Tomás Rivera / Make owner`,
  `form: POST /workspace/owner fields: user_id=… buttons: Make owner`.
- Limitation: the path `/workspace/owner` is fixed by the product, not published.

## E7 — a non-admin cannot reach the Workspace owner page — unmet, expectation_defect

Correction (owner: examiner). The published rule, ADR-WO-001 d6 as amended in
DISTILL, is that `/workspace/owner` follows the rule of the workspace
integrations pages that link to it: a signed-out visitor is sent to sign in, and
a signed-in non-admin gets the uniform 404. My row demanded "not found" for the
signed-out visitor as well, which misreads that contract. The behaviour below is
the promised behaviour; the row, not the product, is at fault. The earlier
conditional `product_violation` reading is withdrawn.

- Member clause, met: `get Lena workspace/owner` -> `status: HTTP/1.1 404 Not
  Found`, `title: Not found`, `Not found / The requested resource does not exist
  or is not available.` — the uniform 404 of A5, not a forbidden page and not the
  owner page. `get Lena workspace/integrations` gives the same 404, so a member
  sees no owner line either.
- Rule confirmed: `get signed-out workspace/owner` -> `status: HTTP/1.1 200 OK`,
  `final-url: https://foundry.example.org/sign-in`, `title: Sign in to Foundry`;
  `get signed-out workspace/integrations`, the page that links to it, answers
  identically (`200 OK`, `final-url: …/sign-in`, `Sign in to Foundry`). The owner
  page therefore follows its linking page, as d6 says. No owner name, no
  forbidden page and no owner page is shown to a signed-out visitor.
- Note, kept from the first pass: other authenticated pages use the 404 rule
  instead — `get signed-out teams` and `get signed-out workspace/invites` both
  answer `404 Not found`, as does `get signed-out no-such-page-xyz`. So the
  instance mixes two rules; that is a shipped-product fact outside this Feature's
  promises, recorded as a note, not as a finding against this candidate.
## E8 — "Make owner" moves ownership to another admin — pass

- Owner page before: `Workspace owner / Priya Raman owns Canzan Labs. / Tomás
  Rivera / Make owner`.
- `browser Priya go workspace/owner click "Make owner" look`:
  `clicked button "Make owner" at 453,148`.
- `get Priya workspace/owner` after: `Tomás Rivera owns Canzan Labs. / Priya
  Raman / Make owner`.
- `get Priya workspace/integrations` and `get Tomás workspace/integrations`:
  both `Tomás Rivera owns Canzan Labs. Change`.
- Limitation: residual power of the former owner is not visible.

## E9 — any admin may change the owner — pass

- Setup `doctor set-owner --workspace "Canzan Labs" --email
  priya.raman@example.org` -> `status: owner-changed`.
- `get Tomás workspace/owner`: `Priya Raman owns Canzan Labs. / Tomás Rivera /
  Make owner`, so the page is open to a workspace admin who is neither the owner
  nor an instance admin.
- `browser Tomás go workspace/owner click "Make owner" look` ->
  `clicked button "Make owner"`; then `get Tomás workspace/integrations` and
  `get Priya workspace/integrations` both read `Tomás Rivera owns Canzan Labs.
  Change`. No refusal.
- Limitation: an instance admin who is not a workspace member was not examined.

## E10 — a target who is not an admin is refused — pass

- `post Priya workspace/owner user_id=01a29fb6-069d-7950-9c0b-c829142ae4c0`
  (Lena, a plain member; her id read from the team members page) ->
  `status: HTTP/1.1 409 Conflict` and the body
  `Only a workspace admin can own the workspace.`
- `get Priya workspace/integrations` after: `Priya Raman owns Canzan Labs.
  Change` — unchanged.
- Limitation: the rendered owner page offers no member as a pressable choice, so
  the row was reached by posting the form by hand, as its lacuna foresaw.

## E11 — demoting the owner is refused and changes nothing — pass (operator port only)

Correction (owner: examiner). Foundry has no web door that changes a workspace
role, so the "workspace members page" my row named as the stimulus does not
exist in the contract. The promise is met at the door that does exist,
`foundry doctor set-role`, and I observed that refusal under **E18**:

- `doctor set-role --workspace "Canzan Labs" --email priya.raman@example.org
  --role member` -> stderr `foundry doctor set-role: priya.raman@example.org
  owns "Canzan Labs"; make another admin the owner first — status: owner`,
  `exit: 4`, stdout empty; `doctor list-users --workspace "Canzan Labs"`
  afterwards still shows Priya `workspace-role: admin` / `workspace-owner: true`.
  Refused, and nothing changed.
- Absence of a web role door, observed: `post Tomás workspace/members/role`,
  `…/set-role`, `…/promote`, `…/demote` (with `email=…` and `role=member`) all
  answer `404 Not Found`, as do `get Priya workspace/members`,
  `workspace/people`, `workspace/admins`, `workspace/roles`, `workspace/users`,
  `workspace/settings`, `admin/workspace/members`, `admin/instance/members` and
  the other candidates scanned. The primary nav of a workspace admin (Tomás) and
  of an instance admin (Priya) holds only Home, Board, Teams, Work map, Invite a
  member, Machine tokens. `/team/backend/members` carries team roles
  (Lead / Make member / Remove), not the workspace role.
- Limitation: established on the operator port only. No user-facing page renders
  the ratified sentence for a demotion, because no page demotes.

## E12 — removing the owner from the workspace is refused and changes nothing — pass

- Door: `POST /workspace/members/remove`, which no page links to (a shipped
  product fact, not this Feature's doing): `get Tomás workspace/members/remove`
  -> `405 Method Not Allowed`, and `get Tomás workspace/members` -> `404 Not
  Found`, so the door is POST-only with no page behind it.
- Field note: `post Tomás workspace/members/remove user_id=<Priya's id>` ->
  `400 Bad Request` / `email required`. The door takes `email`, not `user_id`.
- Refusal, as Tomás, a workspace admin who is not the owner, while Priya owns
  Canzan Labs: `post Tomás workspace/members/remove
  email=priya.raman@example.org` -> `status: HTTP/1.1 409 Conflict` and the body
  `Priya Raman owns this workspace. Make another admin the owner first.` — the
  ratified sentence, exactly.
- Nothing changed: `doctor list-users --workspace "Canzan Labs"` afterwards still
  lists `user-email: priya.raman@example.org / workspace-role: admin /
  workspace-owner: true`. She is still a member, still an admin, still the owner.
- Control, so the 409 is not a door that refuses everyone:
  `post Tomás workspace/members/remove email=lena.park@example.org` ->
  `200 OK` / `member removed`, and the listing afterwards holds only Priya and
  Tomás. The door removes a non-owner and refuses only the owner.
- Limitation: "nothing changed" is read from the operator listing and the pages;
  a partial write that neither renders would not be seen.
## E13 — for a sole admin who owns the workspace, the "last admin" refusal comes first — pass (operator port only)

- Setup on `two-admins`: `doctor set-role --workspace "Ops Guild" --email
  rosa.lind@example.org --role member` -> `status: role-changed`, exit 0, leaving
  Omar the only admin and the owner.
- `doctor set-role --workspace "Ops Guild" --email omar.haddad@example.org
  --role member` -> stderr `foundry doctor set-role: omar.haddad@example.org is
  the only admin of "Ops Guild"; make another member an admin first — status:
  last-admin`, `exit: 4`. One refusal, the last-admin one; the owner refusal
  (`status: owner`) is not shown.
- `doctor list-users --workspace "Ops Guild"` after: Omar still
  `workspace-role: admin` / `workspace-owner: true`.
- Limitation: observed on the operator port, because the members page of the
  row's plan does not exist (see E11). The browser-user form of this row is not
  established.

## E14 — set-owner changes the owner and reports it — pass

- `doctor set-owner --workspace "Canzan Labs" --email tomas.rivera@example.org`
  -> stdout `workspace-id: … / workspace-name: Canzan Labs / owner:
  tomas.rivera@example.org / status: owner-changed`, empty stderr, `exit: 0`.
- `get Priya workspace/integrations` and `get Tomás workspace/integrations`
  after: both `Tomás Rivera owns Canzan Labs. Change`.
- Limitation: an ambiguous `--workspace` name was not examined.

## E15 — set-owner on the current owner reports unchanged — pass

- `doctor set-owner --workspace "Canzan Labs" --email priya.raman@example.org`
  while Priya owned it -> `owner: priya.raman@example.org / status:
  owner-unchanged`, `exit: 0` (A3: exit 0 confirmed).
- `get Priya workspace/integrations` after: `Priya Raman owns Canzan Labs.
  Change` — the same owner.

## E16 — set-owner on a non-admin is refused — pass

- `doctor set-owner --workspace "Canzan Labs" --email lena.park@example.org`
  -> stdout empty, stderr `foundry doctor set-owner: lena.park@example.org is
  not an admin of "Canzan Labs"; only a workspace admin can own the workspace —
  status: not-an-admin`, `exit: 4`.
- `get Priya workspace/integrations` after: `Priya Raman owns Canzan Labs.
  Change` — unchanged.
- Observation on the open point: `owner:` is not printed for the refusal.

## E17 — user listings show workspace-owner: true|false — pass

- `doctor list-users --workspace "Canzan Labs"` -> for each membership
  `workspace-role: member / workspace-owner: false` (Lena),
  `workspace-role: admin / workspace-owner: true` (Priya),
  `workspace-role: admin / workspace-owner: false` (Tomás), `status: OK`,
  `exit: 0`. The new key sits on the line after the existing `workspace-role:`
  line, and exactly one membership per workspace is `true` (verified for three
  workspaces under E1).
- Observation: plain `doctor list-users`, with no `--workspace`, lists no
  workspace membership at all, so neither key appears there; the row is about
  listed memberships, which the `--workspace` listing holds.
- Limitation: "next to" is checked as adjacency in the output, not readability.

## E18 — set-role refuses to demote the owner — pass

- `doctor set-role --workspace "Canzan Labs" --email priya.raman@example.org
  --role member` -> stdout empty, stderr `foundry doctor set-role:
  priya.raman@example.org owns "Canzan Labs"; make another admin the owner first
  — status: owner`, `exit: 4` — the exact ratified line of A4.
- `doctor list-users --workspace "Canzan Labs"` after: Priya
  `workspace-role: admin / workspace-owner: true` — the role is kept.

## E19 — simultaneous owner changes leave exactly one owner — pass (bounded)

- `examine-foundry start slack-connected --replicas 2`; both replicas serve the
  owner page (`get Priya workspace/owner` and `get --replica 2 Priya
  workspace/owner` both render `Make owner`).
- Round 1, two posts released together from one shell, different targets:
  `post Priya workspace/owner user_id=<Tomás>` and
  `post --replica 2 Tomás workspace/owner user_id=<Priya>` — both answer
  `HTTP/1.1 200 OK`, `title: Workspace owner`. Afterwards
  `get Priya workspace/integrations`, `get Tomás workspace/integrations`,
  `get --replica 2 Priya …` and `get --replica 2 Tomás …` all read
  `Priya Raman owns Canzan Labs. Change`, and
  `doctor list-users --workspace "Canzan Labs"` holds one
  `workspace-owner: true` (Priya) and two `false`.
- Round 2, the same target from both replicas at once (`user_id=<Tomás>`):
  both `200 OK`; afterwards both replicas read `Tomás Rivera owns Canzan Labs.
  Change` and the listing holds exactly one `workspace-owner: true` (Tomás).
- Never none, never two, on either replica, in either round.
- Limitation, as the row's lacuna foresaw: a shell cannot place two requests in
  the same instant and a public page cannot show the interleaving, so a clean
  result may mean the writes did not overlap. This row can reject a bad outcome;
  it does not establish the safety property, which belongs to the model and the
  property tests (candidate review).

---

## Overall verdict: accepted

- 18 of 19 fixed rows met; 1 row (E7) unmet, classified `expectation_defect`
  with the examiner as its correction owner. No row records a
  `product_violation`, an `oracle_gap` or an `observation_gap`.
- Every ratified sentence was rendered by the product at a public port and read
  back exactly: `<owner> owns <workspace>.` with `Change` (E5), the page titled
  `Workspace owner` with `Make owner` (E6, E8, E9), `Only a workspace admin can
  own the workspace.` (E10), `Priya Raman owns this workspace. Make another
  admin the owner first.` (E12), `… owns "Canzan Labs"; make another admin the
  owner first — status: owner`, exit 4 (E18, E11), and the CLI statuses
  `owner-changed`, `owner-unchanged` (exit 0), `not-an-admin` (exit 4) with
  `workspace-owner: true|false` in the per-workspace listing (E14..E17).
- Residual limitations, each named in its row and none of them a product
  failure: E11 and E13 are established on the operator port only, because no web
  door changes a workspace role; E3's ownership was read from the operator
  listing, because no fixture viewer can sign in as the new workspace's first
  admin; E19 is bounded — two shell-parallel posts can reject a bad outcome but
  cannot establish the safety property; E2 cannot separate "earliest admin" from
  "lowest id", since ids are time-ordered (A2).
- Referred to candidate review, not examinable from public ports: the
  single-owner database invariant and the absence of any unobserved path that
  breaks it (A6); and, outside E1..E19, the `500 internal error` observed when
  provisioning a workspace whose first-admin email already belongs to another
  workspace (`post Priya admin/instance/workspaces name="Growth Lab"
  email=rosa.lind@example.org`), which left no ownerless workspace behind. This
  acceptance covers the 19 fixed rows; that finding is referred out, not
  accepted.
- Notes on shipped-product facts outside this Feature's promises: the instance
  mixes a sign-in-redirect rule (workspace integrations, workspace owner) with a
  404 rule (teams, workspace invites) for signed-out visitors; and
  `POST /workspace/members/remove` has no page that links to it.
