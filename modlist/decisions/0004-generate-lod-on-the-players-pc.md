# 0004. Generate LOD on the player's PC, with no clicks

- **Status:** accepted (the owner said yes on 2026-12-22). In the list since 0.7.0.
- **Date:** 2026-12-22
- **Summary:** Sovngarde makes the grass cache and the distant world on the player's PC, driving FasterNGIO, xLODGen,
  TexGen and DynDOLOD itself, each into its own output mod.

## Context

The list shows the game's own distant world, which doesn't match its trees, mountains, roads or ground. The owner
called it the biggest problem left, and asked for the generation to run by itself from start to end inside the app.
Almost every comparable list uses the same tools ([../research/lod.md](../research/lod.md)).

CONFLICTS.md ("Generated outputs") asks for a record for each generator. [0003](0003-pgpatcher-on-the-players-pc.md)
is the first. These tools differ from PGPatcher in three ways: they have no autorun switch, they take much longer, and
their plugins end up in the player's saves.

## Options considered

- **Run them on the player's PC, Sovngarde pressing the buttons.** Matches each player's load order. Costs a long run
  and code that depends on the tools' windows.
- **Ship finished output.** Holds many authors' meshes and textures, which CRITERIA.md point 9 rules out, and breaks
  as soon as a player adds a mod.
- **Tell the player how to do it.** What most guides do. The owner asked for the opposite.
- **AnvilLOD,** a newer generator with a real command line. Pre-release, and none of the lists read uses it. Worth
  another look later.

## Decision

Run them on the player's PC.

### The order

1. Grass cache (FasterNGIO).
2. Ground (xLODGen), with SSE Terrain Tamriel Extend on only for this step.
3. PGPatcher, as today.
4. TexGen.
5. DynDOLOD, with its occlusion plugin.

Before them, the records Creation Club content needs from a newer `Update.esm` are added
([MODLIST.md](../../docs/MODLIST.md), "The distant world"): DynDOLOD stops at a plugin that names a missing record.

A step runs only when what it reads changed: a mod or plugin with nothing that can show far away doesn't count
(`lod/reads.rs`), or every list update would ask for half an hour and touch the saves. Each keeps its own
fingerprint, record and progress, as PGPatcher does, and no fingerprint counts another generator's output mod or
plugins as one of the player's mods. A Nexus file counts by its file id, so the lab's copy and the list's copy of a
mod are the same.

### One step

1. **Check:** the game and MO2 are closed, .NET Desktop Runtime 10 is there, and the disk has room.
2. **Write the settings** the tool reads at start, so the window opens already filled in.
3. **Turn the old output off,** but keep it.
4. **Start the tool through MO2** for the profile, writing to a folder outside MO2, as the tools' author asks.
5. **Press only known buttons,** found by process, window class and text. An unknown window stops the step and is
   reported in the tool's words. Never "Save, Zip and Exit".
6. **Decide by the log and the boxes.** The window title isn't proof.
7. **Check the output,** then swap it in as the profile's output mod. If anything failed, the old output goes back on.

### Where things go

- Tools in `<workspace>\Tools\`, downloaded from Nexus or GitHub by exact file, size and hash. Never redistributed.
- The list names the tool versions, not the app: DynDOLOD is an alpha that changes often, so a new one should need
  only a list update.
- One output mod per step and profile, on top of the list in the order above. `DynDOLOD.esm` is the last ESM;
  `DynDOLOD.esp` and `Occlusion.esp` close the load order.

### What the player sees

- A "distant world" card on the Ready screen, with the step it's on, its progress and the time so far. It's a
  pipeline step of its own, after the list is installed.
- The game can be played before it runs, and a failure never blocks Play. Play waits only while it's being made: the
  game and the tools can't share the mod folders.
- Quality follows the graphics preset: DynDOLOD's Low, Medium or High.

## Consequences

- **Saves:** new DynDOLOD plugins on an old save need DynDOLOD's clean save steps. Sovngarde never replaces them
  silently on a profile that has saves: it asks first.
- **The manifest and the installer:** a new schema for the tools and their settings, a new progress phase, and the
  UI review for the Mod list and Ready stages.
- **Time and disk:** measured in the lab on 2026-12-22, at the High preset on a Ryzen 7 9800X3D. A slower PC may take
  more than an hour. DynDOLOD's work files took 15 GB at most, so Sovngarde asks for 25 GB free before that step.

  | Step | Time | Output |
  |---|---|---|
  | Grass cache | 12 s | 365 MB, 40 worlds |
  | Ground (xLODGen) | 11 min 23 s | 2.4 GB, 14 worlds |
  | PGPatcher | 42 s | (it already runs today) |
  | TexGen | 2 min 46 s | 1.8 GB |
  | DynDOLOD and Occlusion | 14 min 18 s | 6.9 GB, 15 worlds |
  | Together | about 30 min | 11.5 GB |
- **Other mods:** mods that only make sense with DynDOLOD are allowed. The "far" grass choice can come back.

## Confirmation

- Every step's log has its success line, for every world.
- No tool window is left open, and nobody clicked one.
- The in-world test passes 16 of 16 on the candidate, and Overwrite gains no files.
- Pictures from the same places, before and after, show the ground, trees and mountains matching near and far.

The lab met all four on 2026-12-22. The in-world test passed 16 of 16 and its save loaded, with no new file in Overwrite.
Pictures from 14 places, same spot, hour and weather, show forests on the far mountains and rock instead of a white blur.
On the installed list (`Default`), the same day, the step made it in 35 minutes (40 the second time), 11.5 GB, and the in-world test passed
16 of 16. Copies of two saves made before it, from lists 0.4.0 and 0.5.0, loaded and ran for 30 seconds each. Not
measured: the frame rate, and a long game on such a save.

## Revisit when

- DynDOLOD gets an autorun switch, or its windows change.
- AnvilLOD, or another command-line generator, is used by established lists.

## What the tools do that nobody wrote down

Seen in the lab on 2026-12-22, with xLODGen v132 and DynDOLOD 222.1:

- xLODGen's log window answers with ANSI bytes. TexGen's and DynDOLOD's answer with normal text. The log files of
  TexGen and DynDOLOD are written only when they close, so the window is read while they run.
- All three read the Steam folder unless the command line names the game, the INIs, the plugin list and the output.
- TexGen refuses an output folder named "textures".
- DynDOLOD ticks no world the first time, and nothing outside it can read the ticks. Sovngarde turns every world on,
  then checks the settings file DynDOLOD saves, before the long part starts.
- DynDOLOD puts itself back to normal priority, so Sovngarde lowers it again while it runs.
- DynDOLOD writes its plugins after "Save and Exit", for some seconds with no window. Asked to close then, it leaves
  them empty. Sovngarde waits for it to leave by itself, then reads each plugin to its end.
- DynDOLOD writes `DynDOLOD.esm` into the game's data first, which is MO2's Overwrite. Stopped before the end, it leaves
  the plugin there and refuses the next run. Sovngarde moves it to its own state folder, before and after each run.
- DynDOLOD's error box leaves out the first sentence of the error. The log window has it whole.
- At the end DynDOLOD opens its summary page in the browser. No setting stops that.
- PGPatcher's plugin has the master flag, so its place is after the last master, not after the last plugin.

## Evidence

- [../research/lod.md](../research/lod.md).
- [DynDOLOD's command line](https://dyndolod.info/Help/Command-Line-Argument) and its author's
  [answer on automation](https://stepmodifications.org/forum/topic/14995-does-dyndolod-support-being-run-from-the-command-line-im-trying-to-automate-my-process/).
