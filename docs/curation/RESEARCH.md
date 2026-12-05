# Discovery and research

How to find candidates, investigate a mod, and write down what you found. Part of the
[curation process](README.md).

Research comes before any download. Its job is to answer one question: should this go into the list, and how? The
answer goes to the owner as a takeaway, before anything is installed.

## When to research

- Every new mod, including one the owner named.
- Every replacement ("a better X than the one we have").
- Every update that changes requirements, game versions or installer options.
- Every time a list health review flags a problem ([TESTING.md](TESTING.md), "List health review").

## Discovery: finding candidates

When the owner names a need instead of a mod ("better roads", "a new start"):

1. **Search Nexus** by name: `curate search <words>` (most endorsed first; `--sort downloads` also works). For a
   category, use the Nexus website. Note each candidate's mod id.
2. **Check what curated lists install:** `curate usage <mod>`. Wabbajack publishes each list's report, with the
   exact files it downloads. Lists on 1.5.97 (those with BEES, most likely), and lists with the same renderer and
   foundations, matter most. A file a 1.5.97 list pins is the strongest evidence that the file works on 1.5.97.
3. **Look at what the list already has** in that area, and what still looks vanilla: `curate coverage` counts the
   game's textures and meshes the lab's mods replace, by folder, and `curate coverage --file <mod> <file>` how many a
   candidate would. Then look in game.
4. **Shortlist two to four candidates.** Then research each one as below.

## Investigating a mod

Start with the `curate` commands ([README.md](README.md), "Tools"). They gather the first sources in seconds:

```powershell
cargo run -q -p sovngarde-cli -- curate info 272
cargo run -q -p sovngarde-cli -- curate files 272
cargo run -q -p sovngarde-cli -- curate describe 272
cargo run -q -p sovngarde-cli -- curate preview 272 175926
```

Then read these sources in this order. Note what each one says, and where.

1. **The Nexus description** (`curate describe`). Requirements and game versions, install notes, load order notes,
   compatibility, incompatibilities, known issues, FAQ. Authors put the review checklist here: the quests, scripts
   and cells a mod touches become concrete checks later.
2. **The Requirements section** (`curate info`, which follows requirements of requirements). Hard requirements,
   with their notes. Also "Mods requiring this file": many dependents means the mod is a foundation, and changing
   its version later is costly. Nexus's list can be incomplete: compare it with the description.
3. **The Files tab** (`curate files`). Every file, not only the main one. Read each file's description: authors
   often write "for 1.5.97" or "for 1.6.1130+ only" there. Note the file id, version, category, size and date of
   each candidate file. Old files are often the 1.5.97 builds: `curate info` names the newest file from before
   Skyrim 1.6.
4. **The changelog** (the Logs tab, or the description). What changed between the file the list would pin and the
   current one.
5. **The Posts and Bugs tabs.** Recent problems, crash reports, and the author's answers.
6. **The Permissions tab.** Only if the list might need a changed copy of the author's files.
7. **The author's other pages.** GitHub releases and source say which game versions an SKSE plugin supports.
8. **The archive's contents** (`curate preview <mod> <file>`, or the file preview on Nexus). They list without
   downloading: plugins, BSAs, SKSE plugins, a `fomod` folder, files that go next to `SkyrimSE.exe`.
9. **After installing in the lab:** the plugin headers (`curate install` prints masters, ESL flag and form
   version) and the SKSE logs. These checks belong to [INSTALL.md](INSTALL.md) and [TESTING.md](TESTING.md), but their results go back
   into the note.

Then check the mod against [CRITERIA.md](CRITERIA.md), one criterion at a time.

## Evidence rules

- **Mark where each claim comes from.**
  - **[R]**: read on the source itself (the mod page, the file list, the author's README). What the `curate`
    commands print from Nexus counts. Their flags don't: a flag is a lead until you've read its source.
  - **[S]**: second-hand (a search summary, a forum post, someone else's list). Treat it as a lead, not a fact.
  - **[L]**: checked locally, in the lab (files, `curate conflicts`, `curate records`, logs, in game).
  - **[O]**: the old list ([skyrim-modlist-decisions](https://github.com/ldallacqua/skyrim-modlist-decisions)):
    what it chose and what the owner found then. A starting point, not a fact about today: check it again.
- **Date the note.** Nexus pages change.
- **Say what you didn't check.** Every note ends with "Not verified".
- **Counting lists measures adoption, not quality.** Say how lists were counted, and count list families once.
- **Don't fill gaps with guesses.** "To check" is a valid answer. A wrong fact in a note survives for years.

## The takeaway

Every investigation ends with a takeaway for the owner, before any download. It says:

- what the mod does, in one or two lines;
- whether it passes the hard criteria, and if not, which one fails and why;
- the recommendation: which files, which installer options, where it goes;
- what needs the owner's decision (or "nothing");
- the files to download: each one's name, Nexus mod and file id, and size, and the total.

For a simple mod that passes everything, the takeaway can go straight to the owner in the conversation. Its
findings then go into the changelog entry and the mod's TOML comments.

## Research notes

Write a note in `modlist/research/<topic>.md` (lowercase, words joined by `-`) when:

- there is a choice between candidates;
- a hard criterion is in doubt;
- the mod touches a foundation, or needs a decision record;
- the findings won't fit in a few TOML comments.

One note per question. When the question comes back later, add a dated section instead of rewriting the old one.

### Template

```markdown
# <The question, or the mod's name>

Checked YYYY-MM-DD. Question: <what the owner asked, in one sentence>. Relevant parts of the list: <the mods and
decisions it touches>.

Sources: <what was read, and how>. <What was downloaded, or "Nothing was downloaded".>

## Takeaway

- <The answer in three to six points.>

**Recommendation:** <what to install, which files, where it goes>.

**Needs the owner's decision:** <the choice, with the options; or "nothing">.

**To download:**

| Mod | Nexus mod / file | Version | Size |
|---|---|---|---|
| … | … | … | … |

Total: <size>.

## The mod

What it does. What it changes: records, assets, scripts, SKSE plugins. Its requirements.

## Candidates

(Only when there is a choice.)

| Candidate | Works on 1.5.97 | Requirements | Lists using it | Maintained | Notes |
|---|---|---|---|---|---|

## Fit with this list

Game version. Requirements. Conflicts to expect. The author's load order notes. Creation Club content. Plugin
budget. Save safety. Settings the list must change.

## Recommendation

What to install, which files and installer options, why, and where each mod goes in the order.

## Not verified

- <Each thing that wasn't checked, and how to check it.>
```

[EXAMPLE.md](EXAMPLE.md) shows a filled-in takeaway.
