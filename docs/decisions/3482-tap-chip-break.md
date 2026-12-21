## #3482 - A tap that breaks the chip, and which controls can run it

**Decided.** A tapping cycle can break chips safely, but only in one form: the control keeps the Z feed synchronized with the spindle turn while the tap backs out and goes in again (rigid tapping with a peck). Then the tap follows its own thread in the two directions, and the back-out does not cut the formed thread. Each other form is refused by name. A thread mill path gets no dips and no parameter.

**What ships.**
- A new Drill cycle choice, **Tap (rigid, chip break)** (`chip_break_tap`). It is never automatic, so each existing project posts as before. The peck is the operation's **Peck depth**. It has no Auto rule: an unstated peck is refused at generation.
- The path: each peck is a feed down at pitch x rpm and a feed back to the R plane at the same feed. No move of the hole is a rapid. The cycle record is a `Tap` with the peck (`CYCLE TAP ... Q n`).
- The post engine refuses a tap record with a peck for each post script that does not declare `tapChipBreak = true`. It refuses a floating-holder tap with a peck for each script.
- The Fanuc post declares the flag. It writes the peck as `Q` on `G84` after `M29 S`, and only with its option `rigidTapM29` on. With the option off it refuses by name. A peck that rounds to `Q0.` is refused, because the control reads Q0 as no peck.

**Why this form is safe, and the facts for each shipped control.** I read each fact for behaviour only. No vendor text is copied.

| Control (post) | The fact | Result |
|---|---|---|
| Fanuc Series 0i-F / 30i-B (`fanuc.cps`) | Operator's manual B-64604EN-2/01 (Machining Center), sections 5.2 "Rigid tapping" and 5.2.3 "Peck Rigid Tapping Cycle (G84 or G74)", and the parameter appendix. `M29 S` before `G84` selects rigid mode, and the mode ends at `G80`. In rigid mode, `G84 X Y Z R P Q F K` with Q above zero is the peck rigid tapping cycle: Q is the depth of each cut. Parameter No. 5200 bit 5 (PCP) selects the back-out: 0 is the high-speed peck cycle, which backs out by the distance in parameter No. 5213; 1 is the peck cycle, which backs out to R and feeds back to that distance above the last cut. Q0 means no peck. A Q given in a block that drills is kept as modal data until `G80` (5.2.3, 5.2.4). Outside rigid mode Q still has a meaning (section 5.1.8 "Tapping Cycle (G84)"): with parameter No. 5104 bit 6 (PCT) = 1, Q on a non-rigid G84 is an unsynchronised peck cycle, which backs out in cutting feed with no hold of Z to the spindle turn. | Posted, with `rigidTapM29` on. Refused by name with it off: the program then does not state rigid mode, and on a control with PCT = 1 the same `G84 ... Q` would run unsynchronised pecks. |
| Doosan DNM, Fanuc i control (`doosan-dnm.cps`) | The same family of control. The post has no option that writes `M29 S`. | Refused (flag not declared). A later change can add the option and the flag. |
| Haas mill (`haas.cps`) | Not established. The Haas pages for G84 did not open from the work host. A search summary says that the mill G84 has a Q peck and that Setting 133 (REPT RIGID TAP) must be on to tap one hole more than one time. The post cannot read a setting of the control. | Refused. A later change needs the manual page and a stated post option for Setting 133. |
| LinuxCNC (`linuxcnc.cps`) | G-code reference, G84: the cycle does not use synchronized motion, and it has no Q word. G33.1: one synchronized move to the depth and back, which ends at its start coordinate. Synchronized moves start at the spindle index, so repeated passes follow the same thread. | Refused. A safe form exists (repeated `G33.1` blocks from one start point to deeper Z). It is not written here: it needs a test on a machine with an encoder. |
| Tormach PathPilot (`tormach.cps`) | The post writes `G84` for a machine that states rigid tapping. I found no documented peck word for that cycle. | Refused. |
| Heidenhain (`heidenhain.cps`, `heidenhain-klartext.cps`) | The TNC has a separate cycle for this work, cycle 209 (tapping with chip breaking), beside cycle 207. The two posts write 206 and 207 only. | Refused. A later change can write cycle 209. |
| Sinumerik ISO, Sinumerik 810M, Mazak, Mach4, Centroid | Not read for this decision. | Refused. |
| Grbl, grblHAL, FluidNC, TinyG, Carvera, Mach3, RichAuto | These posts refuse each tap already. | Refused. |
| Lathe posts | Not read for this decision. | Refused. |

The Fanuc facts are checked against two public Fanuc manuals: B-64604EN-2/01 (Series 0i-MODEL F, Machining Center), which `fanuc.cps` already cites, and B-64304EN-2/01 (Series 0i-MODEL D / 0i Mate-MODEL D, Machining Center), which has the same text in the same sections. Each fact was read for behaviour only. The safety of the posted block does not depend on the PCP setting: see the next point. The post closes the modal Q: each move to another hole ends the group with `G80` (#994), each section ends with `G80`, and `Q` is part of the cycle signature, so a second tap record at the same hole with no peck closes the group and writes a new `G84` with no `Q`. A pin holds the last point.

**The path and the control parameter.** The control, not the program, selects how far each back-out goes. The path shows each back-out to the R plane. That is the longer of the two motions, and the short back-out stays inside it on the same axis. Thus the verifier and the simulation read each point that the control can reach, and the cut material is the same. The machining time in the path is the upper limit.

**Simulation and verification.** The back-outs are feed moves on the hole axis, between the bottom and the R plane. The rapid-in-material law reads no rapid inside the thread. The simulation sweeps the tap at its thread core, as for a plain tap (#266). The reach law reads the same bottom. The post writes one cycle block and suppresses the moves of the hole, as for each cycle.

**Thread mill paths.** A thread mill cuts an interrupted cut: each tooth enters and leaves the material one time for each turn of the tool, so the chip is short. A dip in a helical pass would leave a mark on the thread flank. A thread mill path gets no chip-break dips, and there is no parameter that needs a refusal.

**Considered and dropped.**
- To read the peck of the plain Tap cycle. A project that holds a tap and an old peck value would post a different program, or be refused on most posts. The choice must be explicit.
- A new `CycleKind`. The stream already has the Q word on each cycle record, and a new kind changes each match in each crate that reads the kind. A tap with a peck is still a rigid tap for each law that reads the kind.
- A back-out by a short distance in the path. The distance is a control parameter that the program does not know.
- A rapid back-out. A rapid is not synchronized and would cut the thread.
- An Auto peck for a tap. The depth that breaks the chip depends on the material and the tap. A guess would be silent.
- A refusal in each post script. One gate in the engine closes the whole class, and a user post script is refused too.
- To write `Q` on `G84` from the Fanuc post without `M29`. A control with parameter No. 5200 bit 0 set taps rigid on `G84` alone, but the program cannot show that the parameter is set. With parameter No. 5104 bit 6 (PCT) = 1 and no rigid mode, the same block is an unsynchronised peck cycle (B-64604EN-2/01 section 5.1.8). This is why the post refuses the peck without `M29`.

**A peck on a tap record now has a meaning.** Before this change each post ignored the Q value of a `TAP` record, and the program never wrote one that was not 0. Now a `TAP` or `FLOATINGTAP` record with Q above 0 is a chip-break tap and goes through the gate. A hand-written stream that carries such a Q is refused on each post without the flag. Five test fixtures carried a Q on a tap that no test read; they now state Q 0 for a tap.

**Not done.**
- The G-code reader (`crates/gcode`) refuses Q on G84 by name. A posted chip-break program that is opened in the G-code reader is refused, not shown without its pecks. Read-back reads only the Klartext post today, and that post refuses the cycle.
- `assets/posts/AGENTS.md` lists the manifest flags. It is a process file, so this change does not add `tapChipBreak` to it.
- No lathe post writes the cycle. The lathe's axial drill makes the same chain, and each lathe post is refused it by the engine. The cross drill refuses the choice at generation, with the other tap cycles.

**Cost to change later.** A new post costs the flag, the block and its pin, and a row in the table above. The path stays correct for a control whose back-out stays on the axis between the bottom and the R plane. A control that backs out above R needs a change of the chain. If the choice becomes a property of the plain Tap, the project word `chip_break_tap` must still load.
