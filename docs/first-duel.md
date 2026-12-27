# Change the pickup duel’s scoring rule

Two players race for one pickup. Change the reward, catch the wrong score, then replay a race where a late release changes the winner. Place the matching `ax-devkit` and `ax-console` binaries side by side in one trusted directory on `PATH`. Start in a fresh writable directory. No checkout, window or network connection is needed. In Windows PowerShell pipe each AX command to `Out-Host` to wait for it and check `$LASTEXITCODE` before continuing.

## 1. Run the unedited game

```sh
ax-devkit copy pickup race
ax-devkit test race
```

Each run prints its test folder. Rename it before the next run if you want to keep it. DevKit exports the game and asks Console to play the four cases in [race/tests.json](../examples/pickup/round-tests.json). `tie`, `second` and `late` check the winner. `opening` checks the first 15 ticks with a delayed start by seat one. The race must still be in progress.

Open [race/main.luau](../examples/pickup/round.luau). The round uses one seeded random draw to place the pickup. With seed 2 and no saves, it starts at x = 80 and the players start at 20 and 140. Each moves one pixel per three held ticks. The first player to five points wins the match. In `tie` both hold for each race and let go for one tick in between. They first arrive together on tick **179** (counting from zero). The game moves both players before checking for contact in seat order, so seat one takes every race and wins **5–0** on tick **903**.

## 2. Make the test fail, then recover

Change `local reward = 1` to `local reward = 2` in `race/main.luau`, save it and run:

```sh
ax-devkit test race --scenario tie
```

Expect exit 1. The game now reaches five points in three races and reports **6–0** at tick 541 against the original **5–0** expectation at 903. Each race took exactly as long. Restore `local reward = 1`, save and repeat the command. It should pass. Leave the expected scores alone.

## 3. Move the ROM and replay the late release

From the folder containing `race`, run the full suite again and export your restored game.

```sh
ax-devkit test race
ax-devkit export race race.axrom
```

Create a fresh folder called `replay`. Move `race.axrom` there. Copy just `case-2.axr` from the test folder this run printed into `replay`. Enter `replay` and use the same Console executable that recorded the match.

```sh
ax-console run race.axrom --replay case-2.axr --inspect initial --watch pickup --out start
ax-console run race.axrom --replay case-2.axr --inspect confirmed:903 --watch score.2 --out contact
ax-console run race.axrom --replay case-2.axr --inspect confirmed:905 --watch score.2 --out reset
```

Open `report.json` in each output directory and read `inspection.value`. Use fresh output names if you repeat a command.

| Directory | Value | What happened |
| --- | ---: | --- |
| `start` | 80 | The pickup is between the players before tick 0. |
| `contact` | 5 | Seat two leads 4–0. Seat one releases at tick 903. After correcting the late input, the players are at 79 and 80. Seat two wins **0–5**. |
| `reset` | 0 | Seat two releases at 904, so both buttons are up. Both players press together at 905. Positions reset to 20 and 140 and both scores clear. The confirmed `result` still says **0–5** at 903. |

The `late` checks follow both positions, both scores, the target and both winning streaks. Repeat the last command with `--watch streak.2 --out streak` in place of `--watch score.2 --out reset`. Seat two keeps one win across the rematch. [Try it across launches](console.md#local-progress-on-windows) with this ROM. To see a wrong position fail even with the right winner, try the [late replay negative control](console.md#reproduce-a-late-pickup-release) from the parent directory with a fresh project name.
