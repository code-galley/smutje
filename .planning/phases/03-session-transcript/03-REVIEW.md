---
phase: 03-session-transcript
reviewed: 2026-11-17T23:18:16Z
depth: standard
files_reviewed: 15
files_reviewed_list:
  - bins/client/src/chat_stream.rs
  - bins/client/src/main.rs
  - bins/client/src/reducer.rs
  - bins/client/src/theme.rs
  - bins/client/src/ui/composer.rs
  - bins/client/src/ui/fixtures.rs
  - bins/client/src/ui/markdown.rs
  - bins/client/src/ui/mod.rs
  - bins/client/src/ui/screen_tests.rs
  - bins/client/src/ui/test_harness.rs
  - bins/client/src/ui/text.rs
  - bins/client/src/ui_context.rs
  - bins/client/src/ui_editor.rs
  - bins/client/src/ui_session.rs
  - docs/decisions.md
findings:
  critical: 2
  warning: 8
  info: 6
  total: 16
  necessity: 1
status: issues_found
---

# Phase 3: Code Review Report

**Reviewed:** 2026-11-17T23:18:16Z
**Depth:** standard (per-file, in context, with cross-file tracing of the cache, the reducer and the server's event order)
**Files Reviewed:** 15
**Status:** issues_found

## Summary

Scope was separated with `git diff 66a4ea4..HEAD` per file, so `chat_stream.rs` and `ui/markdown.rs` are wholly new and every finding below is this phase's unless it says otherwise.

The derived stream model is in good shape: `items` is total over `Part`, keys are part ids, the compaction anchor is emitted at the message it precedes, the orphan is placed at its arrival index, and the tests assert *indices* and *geometry* rather than presence. The reducer's commit-by-id merge is a genuine improvement over `*existing = message`, and the `is_streaming` rewrite removes the inverted predicate the phase set out to delete.

The defects cluster in `ui/markdown.rs`. Its `Key` does not cover everything `build_job` reads: the type scale is missing entirely (**CR-01**, reachable from the shipped font-size slider) and the text is present only as its byte length (**CR-02**, so any replace-in-place at equal length is invisible). The T-03-06 caps are applied to fenced code only, so the fallback `Pre` block — the arm that any table lands in — is unbounded (WR-01). The cache's eviction is clear-all, which degenerates past the cap (WR-02).

Also worth fixing before Phase 5 consumes this: `ItemKey` is used as a *process-global* salt for both the markdown cache and `push_id`, but only `ItemKey::Part` is unique across sessions (WR-03); and the transcript's scroll salt names the session but not the *mount*, so the focus mode this phase anticipates would share one offset (WR-04).

Note on the copy fix: `esc` and `!` are gone, and the rewritten test can fail — but the same function still advertises two shortcuts nothing implements, one of which the phase's own decisions say cannot exist (WR-06).

## Critical Issues

### CR-01: The markdown cache key omits the type scale, so a font-size change leaves every cached job at the old size

**File:** `bins/client/src/ui/markdown.rs:665-671` (`Key`), `728-736` (`show_text`), `847-886` + `1014-1017` (`build_job` / `mono_style` read the scale)

**Issue:** `Key` is `{ item, text_len, width, dark }`, but every job a cache entry holds embeds a `FontId` derived from `theme::type_scale(ctx)` (`inline_job` at `:900`, `mono_style` at `:1015`). The cache lives in `egui::Context` memory (`cache_id()` at `:708`), which survives screen changes, and `Key::width` is a width *in points*, which does not change when the font grows or shrinks. So:

1. Open a session; scroll it, so several prose items are cached.
2. Settings → font size slider (`bins/client/src/ui_settings.rs:774`) → `apply_theme` sees the changed key and calls `theme::apply`, which installs a new `TypeScale` (`bins/client/src/theme.rs:868-873`).
3. Return to the session. `text_len`, `width` and `dark` are all unchanged, so every one of those entries **hits** and paints its stale `FontId`.

The visible result is a transcript where messages read before the change stay at the old size and messages read afterwards use the new one, in the same frame, forever. `a_theme_change_misses_the_cache` (`:1453`) does not catch it because it flips `ThemeChoice`, which happens to flip `dark`.

The `Key` doc comment claims it is "keyed by everything a job depends on" (`:659-664`); it is not.

**Fix:** put the scale in the key. `theme::type_scale` already stores the resolved scale in `ctx.data` under `scale_id()`, so the cheapest correct discriminator is its base size in tenths:

```rust
// theme.rs
/// The active type scale's base size in tenths, for cache keys.
#[must_use]
pub fn scale_key(ctx: &egui::Context) -> u32 {
    (type_scale(ctx).base() * 10.0).round() as u32
}

// markdown.rs
pub struct Key {
    item: ItemKey,
    text_len: usize,
    width: u32,
    dark: bool,
    scale: u32, // <- theme::scale_key(ui.ctx())
}
```

and extend `the_cache_misses_after_the_text_grows_the_width_changes_or_the_theme_flips` with a `scale` miss plus a frame test that renders at 15 pt, changes the size, and asserts the second frame's galley height differs.

### CR-02: The cache identifies text by byte length, so a replace-in-place at equal length serves the previous job indefinitely

**File:** `bins/client/src/ui/markdown.rs:666-671` (`text_len`), `730-736`, `759-762` (blind reuse of every index below `jobs.len()`)

**Issue:** Nothing in the key or the cache entry identifies the *content*; `text_len: text.len()` is the whole of it, and `show_cached` reuses `jobs[i]` for every `i < known` without comparison. A part whose text is replaced with different text of the same byte length therefore paints the old text until the item's text length, the viewport width or the theme changes.

The client models exactly this replacement as authoritative, so this is not a hypothetical:

- `MessageUpdated` — "the commit replaces the parts, which is the authoritative end of the stream" (`reducer.rs:126-132`), whose merge arm replaces each part wholesale (`reducer.rs:345-364`). The reducer already documents that content can change at commit (the kind flip).
- `apply_history` — the REFRESH button (`ui_session.rs:43-49`, `208-212`) merges freshly fetched messages over the existing ones in place (`reducer.rs:231-236`), so any server-side edit or normalisation arrives here.

The streaming path (append-only `apply_delta`) is safe, which is why `a_grown_text_misses_the_cache` (`:1434`) passes; it tests the one case the key happens to get right.

**Fix:** carry a content fingerprint instead of a length. A 64-bit hash of the bytes is enough and costs one linear pass over text the parser already walks:

```rust
let mut hasher = std::collections::hash_map::DefaultHasher::new();
text.hash(&mut hasher);            // std::hash::Hash for &str
let lookup = Key { item: key, text_hash: hasher.finish(), width, dark, scale };
```

If hashing per frame is unwelcome, store the `String` in the entry beside the jobs and compare it on hit (that allocates on insert only). Either way, delete `text_len` — a length that is also stored as a hash input is dead weight.

## Warnings

### WR-01: The T-03-06 caps cover fenced code only; the `Pre` fallback — where tables land — is unbounded

**File:** `bins/client/src/ui/markdown.rs:29-33` (the caps), `560-623` (`fence_job` applies them), `871-884` (`Block::Code` and `Block::Pre` build jobs)

**Issue:** `MAX_FENCE_LINES`/`MAX_FENCE_CHARS` are enforced in `fence_job`, which only `Block::Code` reaches. The very next arm, `Block::Pre(lines)`, does `lines.join("\n")` and appends the whole thing to one `LayoutJob` with no cap at all, and `Block::Paragraph` likewise lays out its whole text. `Pre` is the parser's *default arm* for anything starting with `|`, `<`, `![`, `[^` (`is_pre_start`, `:285-292`) — so an agent that prints a 5 000-line markdown table produces one `Pre` block with 5 000 lines in a single unbounded job, re-shaped on every cache miss (and every frame, per WR-02).

That is not a stall of a "hostile message" in the abstract; a long table is ordinary agent output, and the module doc claims the frame is protected (`:11-13`, `:554-559`).

**Fix:** apply the same two caps in `build_job`'s `Pre` arm (and reuse one helper so the two cannot drift):

```rust
Block::Pre(lines) => {
    let (font, line_height) = mono_style(ui);
    let mut job = LayoutJob::default();
    for line in lines.iter().take(MAX_FENCE_LINES) {
        job.append(&truncate_chars(line, MAX_FENCE_CHARS), 0.0,
            plain_format(font.clone(), colors.text_muted, line_height));
        job.append("\n", 0.0, plain_format(font.clone(), colors.text_muted, line_height));
    }
    job
}
```

If prose paragraphs must stay uncapped (they are the user's answer), say so where the caps are declared, because right now the module reads as if the cap is global.

### WR-02: The cache's clear-all eviction makes it worse than no cache once the transcript exceeds 512 items

**File:** `bins/client/src/ui/markdown.rs:690-701`

**Issue:**

```rust
fn put(&mut self, key: Key, jobs: Vec<LayoutJob>) {
    if self.entries.len() >= MAX_CACHE_ENTRIES { self.entries.clear(); }
    self.entries.insert(key, jobs);
}
```

The transcript paints *every* item (`ui_session.rs:523-532`, no culling), and `show_text` is called once per prose item. With more than 512 prose items the working set exceeds the cap, so each frame fills 512 entries from the top of the list, clears them at item 513, fills again — and the entries the *previous* frame ended with were among those cleared. Steady state is a full miss for every item, every frame: the cache pays a hash lookup, a `Vec<LayoutJob>` clone-out and an insertion per item and returns nothing. Long sessions are exactly where the cache was supposed to help.

**Fix:** evict one entry, not all of them, and keep the newest (the ones a reader at the bottom is looking at):

```rust
fn put(&mut self, key: Key, jobs: Vec<LayoutJob>) {
    if self.entries.len() >= MAX_CACHE_ENTRIES && !self.entries.contains_key(&key) {
        // The bottom of the transcript is what a reader at the bottom watches.
        if let Some(oldest) = self.order.pop_front() { self.entries.remove(&oldest); }
    }
    self.entries.insert(key, jobs);
    self.order.push_back(key);
}
```

(or simply skip the insert when full — a miss for an unknown item is cheap, a full rebuild is not). Add a test that paints `MAX_CACHE_ENTRIES + 64` items twice and asserts the second pass is mostly hits; the current `the_cache_is_bounded` only asserts the bound, which the thrashing policy satisfies.

### WR-03: `ItemKey` is a process-global salt, but only the `Part` variant is unique across sessions

**File:** `bins/client/src/ui/markdown.rs:703-710` (the `cache_id` justification), `bins/client/src/chat_stream.rs:37-43` (`ItemKey`), `bins/client/src/ui_session.rs:528` (`push_id`)

**Issue:** The comment justifies the single global cache slot with "`ItemKey::Part(PartId)` is unique per part, so a job keyed by it cannot be served to another item". `ItemKey` has a second variant, and `Compaction(usize)` is an *index into that session's* `compacted` vector — session A's marker `0` and session B's marker `0` are the same key. Two sessions whose summaries have the same byte length, at the same width and theme, therefore paint each other's summary (`Cache` is in `ctx.data`, which outlives a session switch, `:708-710`).

The same reasoning applies to `ui.push_id(item.key())` — per-item egui state is only disambiguated by the scroll area's salt, which is per session (see WR-04).

Today the only caller of `show_text` is the `Prose` arm (`ui_session.rs:566, 573`), so the cache collision is not reachable *yet*; the marker row paints through `Label`, not markdown. It becomes reachable the first time any painter passes a non-`Part` key — which is precisely the kind of "Phase 5 reuses it" change the module advertises.

**Fix:** make the key self-describing instead of relying on a caller property:

```rust
fn cache_id(session: SessionId) -> egui::Id {
    egui::Id::new(("smutje-markdown-cache", session))
}
```

and thread the open session id through `show_text` (the painter has it in `self.selected_session`). Alternatively, drop `ItemKey::Compaction` from the key space and give `StreamItem` a distinct `ItemKey::Marker(MessageId, usize)`.

### WR-04: The transcript's scroll salt names the session but not the mount, so two mounts of one session share an offset

**File:** `bins/client/src/ui_session.rs:261-273` (the salt and its comment), `528-530` (`push_id`)

**Issue:** The comment says the salt exists because "two mounted transcripts (Phase 5's focus mode, a phone sheet) would otherwise share this area's offset". Salting with `("transcript", session_id)` fixes the case where the two mounts show *different* sessions and does nothing for the case the focus mode actually is: the same session painted twice (main column + focused pane). Both mounts hash to the same `ScrollArea` id, so they share one offset, one `stick_to_bottom` state and one set of `push_id(item.key())` slots — which is why `thinking_block`'s `id_salt("thinking")` and the `system-message`/`file-diff` collapsing headers depend on that salt for their per-item state.

`two_sessions_keep_different_offsets` (`:1566`) proves the different-session case only.

**Fix:** add a mount discriminator supplied by the caller:

```rust
// session_view(ui, mount: &'static str) or a u64 counter
.id_salt(("transcript", session_id, mount))
```

with a test that renders two `session_view` transcripts for the same `SessionState` in one frame, scrolls one, and asserts the other's `at_bottom` is untouched.

### WR-05: Empty inline spans paint nothing, so characters disappear from the rendered text (and `no_input_line_is_lost` cannot see it)

**File:** `bins/client/src/ui/markdown.rs:379-387` (inline code), `389-419` (strong/emphasis), `496-505` (`link_at`), `1263-1293` (the totality test)

**Issue:** `parse` never loses a *line* — the flush discipline (`:126-231`) is sound and I could not construct a line that reaches no block. The painted text is a different matter, because three constructs accept an empty body and an empty body paints nothing:

| input | spans | painted |
|---|---|---|
| `` `` `` (a line of two backticks) | `Code("")` | *(the whole line vanishes)* |
| `***bold italic***` | `Strong([Text("*bold italic*")]) + Text("*")` | `*bold italic**` (two asterisks lost) |
| `[](https://x)` | `Link { text: [], .. }` | *(nothing)* |

`***x***` is the realistic one. It is a common agent idiom, two of its six markers are swallowed at the closing delimiter (`strong_close` takes the first two of the trailing `***`, then the last one has no partner), and the result is visibly mangled inside a sentence.

`no_input_line_is_lost` cannot catch any of this: it asserts against `flatten`, which *re-serialises the block model*, so `Strong([])` flattens back to `****`. The test proves the model kept the characters, not that the painter shows them.

**Fix:** require non-empty bodies, and assert on painted text:

```rust
// inline code: an empty span is not a span
if ch == '`' && let Some(close) = find_from(text, index + 1, "`") && close > index + 1 { … }

// strong/emphasis: refuse an empty body at close time
strong_close(...).filter(|close| *close > index + 2)
```

and add a property test over `flatten_painted(parse(input))` (a flatten that emits only what the painter would draw, skipping empty spans) instead of `flatten`.

### WR-06: The composer still advertises two shortcuts nothing implements — one of which this phase's own decisions forbid

**File:** `bins/client/src/ui/composer.rs:128-136`, `165-174`

**Issue:** The `esc interrupt` keycap was removed with the comment "a key hint that does nothing is a lying control" (`:130-133`). The two hints left in that same loop have the same problem:

- `tab switch agent` — nothing switches agents. `Session.agent` is create-only this milestone, and `docs/decisions.md` ("No ModeToggle in the chat header") records the decision precisely because "an inert control is exactly the lying control the milestone's Out-of-Scope table rejects". There is no Tab handler outside the editor and egui's own focus traversal (`grep Key::Tab`: only `ui_editor.rs:1861-1862`, `editor_util.rs:192`).
- `ctrl+p commands` — the only `Key::P` consumer is the *editor's* file finder (`ui_editor.rs:814`, `open_finder`). There is no command palette on the session screen; `app.rs` consumes only `cmd+K` and `cmd+Enter`.

`the_agent_chat_prompt_advertises_no_shell_escape_or_interrupt` checks `placeholder(true)` for `'!'` and `"esc"`, and never looks at the keycap list — so the copy it was written to protect is the copy that is still wrong.

**Fix:** delete both keycaps (the prompt-style composer is gallery-only today: `prompt_style(true)` is called only from `ui/gallery.rs:517`), or gate them behind the features that make them true. If the esc case is to stay covered, hoist the hint strings into a `const HINTS: &[&str]` beside `placeholder` so the test can assert over it:

```rust
pub const PROMPT_HINTS: &[&str] = &[]; // nothing to advertise yet
```

### WR-07: A reused `call_id` attaches one result to two call rows and drops the other result

**File:** `bins/client/src/chat_stream.rs:235-249` (first-wins indexing), `319-326` (every call reads the same result), `328-333` (the second result is suppressed)

**Issue:** `results` maps `call_id -> first result`, and *every* `ToolCall` with that id renders `results.get(call_id)`. If two assistant messages carry a `ToolCall` with the same `call_id` — the protocol guarantees nothing here, it is only "provider-assigned" (`crates/protocol/src/model.rs:209-213`) — then:

- both rows show the *first* call's output, and
- the second result never paints at all, because `calls.contains` treats it as attached.

So a later tool run displays an earlier run's output under its own target. `the_first_result_wins_for_a_duplicate_call_id` (`:560`) asserts this behaviour for duplicate *results*; it is the wrong policy for duplicate *calls*, and no test covers that shape.

**Fix:** pair positionally and consume each result once — a result belongs to the nearest *preceding* call with that id:

```rust
// first pass
let mut pending: HashMap<&str, VecDeque<&Part>> = HashMap::new(); // results in order
// second pass, per call
let result = pending.get_mut(call_id.as_str()).and_then(VecDeque::pop_front);
```

Then a duplicate id consumes two results in order, and a result with no remaining call is an orphan (which is what D-40 already says it is).

### WR-08: `checkpoints > 0` is an impossible-state guard, and the comment justifying it states the opposite of what the reducer does

**File:** `bins/client/src/ui_session.rs:140-151`, `bins/client/src/reducer.rs:202-216`
**Category:** necessity

**Issue:** The header gates the turn label on `last_checkpoint.is_some() && checkpoints > 0`, justified by "a checkpoint can arrive before the counter is bumped, and the counter alone would print a turn with no change id." Both fields are assigned in the *same* match arm, in this order:

```rust
self.checkpoints = self.checkpoints.saturating_add(1);   // reducer.rs:207
self.last_checkpoint = Some(SyncCheckpointResponse { … }); // reducer.rs:211-215
```

`last_checkpoint` is assigned nowhere else (`grep last_checkpoint`: this arm, `SessionState::default`, and doc/tests), and `checkpoints` is only ever incremented, never reset, so it cannot return to 0 once a checkpoint exists. There is no interleaving that observes one without the other: the guard is unreachable-false, and the stated reason for it cannot occur. The comment will mislead the next reader into preserving a condition that protects nothing.

**Fix:** drop the filter, and fix the comment:

```rust
let turn_label = self.session.last_checkpoint.as_ref().map(|checkpoint| {
    format!("turn {} · jj {}", self.session.checkpoints, text::short_change(&checkpoint.change.change_id, 4))
});
```

(`a_session_without_a_checkpoint_paints_no_turn_label` already pins the only real case, and it stays green.)

## Info

### IN-01: A compaction marker whose anchor is absent from `messages` is silently dropped

**File:** `bins/client/src/chat_stream.rs:257-262` (the anchor table), `275-283` (emission), `366-374` (the end-of-list fallback)

**Issue:** Markers are emitted only while walking `state.messages`; the final loop emits only markers with `before.is_none()`. A marker with `before == Some(id)` whose message is not in `messages` appears nowhere — the exact loss the second loop exists to prevent ("a marker with nothing after it is still a fact about the log"). Not reachable from today's reducer, which cannot remove a message, but `items` is a public pure function whose doc promises totality over `SessionState`, and Phase 5 is told to consume it unchanged.

**Fix:** treat an anchor that names a missing message as no anchor:

```rust
let present: HashSet<MessageId> = state.messages.iter().map(|m| m.id).collect();
for (index, marker) in state.compacted.iter().enumerate() {
    if marker.before.is_none_or(|before| !present.contains(&before)) { …push at end… }
}
```

### IN-02: `starts_message` is computed for the compaction marker and discarded

**File:** `bins/client/src/ui_session.rs:546-553`

**Issue:** `None => true` is the only place `starts_message` can be true for a row that has no message, and the `CompactionMarker` arm (`:676-682`) ignores it. The arm reads as if it starts a header, and a future edit that added a header there would double up. Dead value plus a misleading arm.

**Fix:** make the intent explicit — `let Some(message) = item.message() else { /* marker: no header */ };` at the top of `paint_item`, and compute `starts_message` only inside the message-bearing arms.

### IN-03: `fence_job` leaves a blank line under every code block and truncates silently

**File:** `bins/client/src/ui/markdown.rs:571-621` (`job.append("\n")` per line, including the last), `572-576` (the cap break), `651-657` (`truncate_chars`)

**Issue:** Three small display dishonesty items in one function. (a) The trailing `"\n"` after the last source line adds an empty line inside the frame, so `Block::Code` and `Block::Pre` do not agree on the block's height. (b) `line_index >= MAX_FENCE_LINES` *drops* the remaining lines with no marker, and (c) `truncate_chars` cuts a line at 4 000 characters with no ellipsis — while `ui_session.rs:592-595` says of prose "Prose above is never truncated — a truncated answer is a wrong answer", and a fence *is* prose. A silent cut in the one place a user is reading code is the wrong message.

**Fix:** append the newline only when another line follows; when either cap truncates, append one dimmed `… truncated` section (or a `⋯ N more lines` line) so the frame says what it dropped.

### IN-04: A cache hit never repairs a short job vector, so the tail is rebuilt every frame

**File:** `bins/client/src/ui/markdown.rs:759-794`

**Issue:** `show_cached` grows `jobs` and builds the missing blocks, but the hit path returns without `put`, so the stored entry keeps its original length. Any key that ends up with more blocks than were cached (equal length with a different block split — WR-05's territory, or a race with a changed `parse`) re-shapes the tail on every frame forever. Low impact once CR-02 is fixed, but the asymmetry (`miss` repairs, `hit` does not) is a trap.

**Fix:** after `show_cached` on the hit path, write the (possibly grown) `jobs` back when `jobs.len() != known`.

### IN-05: `docs/decisions.md` cites two line numbers that no longer exist

**File:** `docs/decisions.md:1343`, `bins/client/src/reducer.rs:342`

**Issue:** `decisions.md:1343` says the editor's syntax call site "imports the theme's (`ui_editor.rs:1325`)"; the actual call is at `ui_editor.rs:1929` (the hoisted `syntax_for` was removed at `:1914` in this diff, which moved the line). `reducer.rs:342` justifies the kind flip with "`PartDelta` carries no kind (`reducer.rs:294-296`)"; the arm and its comment are at `reducer.rs:301-303`. Both references are the kind a future reader trusts instead of re-reading; `markdown.rs:61-66` and `:997-1008` in the same section are correct, which makes the wrong ones harder to spot.

**Fix:** point them at the symbols, not the offsets ("`theme::syntax_color` in `ui_editor::append_highlighted`", "the `_ => {}` arm of `apply_delta`"), or refresh the numbers.

### IN-06: `TranscriptView` is app-global, so `at_bottom` and `jump_to_latest` leak across a session switch

**File:** `bins/client/src/ui_session.rs:27-39`, `267-271`, `286-294`, `301-305`; `bins/client/src/app.rs:77-82`

**Issue:** One `TranscriptView` per `ClientApp`, while the offset itself is per session (correctly, via the salt). Two consequences: (a) for one frame after a switch, `at_bottom` is the previous session's verdict, so the `↓ latest` overlay can flash over a session that is already at its bottom; (b) `jump_to_latest` survives a switch, and on an empty transcript it can never be consumed — the empty path returns before `last_rect` is set, so the flag stays armed (`jump` is only cleared inside `if let Some(rect)`).

**Fix:** key the view state by session (`HashMap<SessionId, TranscriptView>`), or reset `at_bottom`/`jump_to_latest` in `open_session`; and clear `jump` when `last_rect` is `None`.

### IN-07: A reconnect-race placeholder keeps `session.updated_at` as its `created_at` and can sort to the wrong place

**File:** `bins/client/src/reducer.rs:263-315` (`apply_delta`), `317-329` (`merge_parts` arm), `368` (the sort). Pre-existing: the placeholder and the merge arm predate this diff; only the `created_at` assignment in the commit arm (`:363`) is new.

**Issue:** `apply_delta` creates the placeholder with `created_at = session.updated_at` and pushes it at the end of `messages` (no sort, which is what puts the streaming row last, correctly). When the late `MessageCreated` merges into it, the `merge_parts` arm updates parts, role and author but not `created_at`, and then `upsert` sorts — by the placeholder's stale timestamp. If `session.updated_at` precedes the last user message, the reply is re-ordered *above* it, which is the one thing the commit-by-id merge was written to prevent ("identity and position are what must not move", `:341-343`). `MessageUpdated` repairs it at commit, so the window is one message, but it is the window a reader is looking at.

**Fix:** in the `merge_parts` arm, adopt the server's `created_at` when the existing message was a placeholder (`existing.created_at = message.created_at;` — the same line the commit arm already has).

---

_Reviewed: 2026-11-17T23:18:16Z_
_Reviewer: gsd-code-reviewer_
_Depth: standard_
