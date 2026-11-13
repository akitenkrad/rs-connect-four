**English** | [日本語](strategy.ja.md)

# Strategy and search

## What is known

Connect Four on the standard 7 × 6 board is solved: the first player wins with perfect play by starting in the centre column (Allen and Allis, independently, 1988). Starting in any other column lets the second player draw or win.

Small boards are easy to solve completely, and rs-connect-four does so in its tests:

| Board | Result with perfect play |
|---|---|
| 4 × 4 | Draw |
| 5 × 4 (5 columns, 4 rows) | Draw — the three middle columns draw, the two edge columns lose |
| 4 × 5 (4 columns, 5 rows) | Draw — every first move draws |

## Threats and double threats

A *threat* is an empty cell that would complete four for one player. Because discs fall, a threat only matters once the cell below it is filled — so threats can be prepared long before they become playable.

The usual way to win is a **double threat**: two cells that each complete four, both playable at once. The opponent can block only one.

The sample record [`examples/records/standard-red-wins.c4rec`](../examples/records/standard-red-wins.c4rec) ends this way:

```text
. . . . . . .
. . . . . . .
. . . Y . . .       After Yellow's 14th move, Red has three in a row
. . R R R . .       on the third row (columns c, d, e). Dropping in b or f
. Y Y R R Y .       completes four, and Yellow cannot block both.
. Y R R Y Y .
```

## How the CPU thinks

The search lives in `src/search.rs`.

- **Bitboards.** Each column uses `rows + 1` bits of a `u128`, which fits every board up to 10 × 10. Making a move and checking for four are a few bit operations.
- **Negamax with alpha-beta pruning**, a **transposition table**, and **centre-first move ordering**.
- **Iterative deepening** with a time limit: the search deepens until the deadline, then answers with the deepest completed result.
- **Heuristic evaluation** at the horizon: open lines of three and two for each side.

| Difficulty | Depth | Time | Notes |
|---|---|---|---|
| Easy | 2 | — | Plays a random column 40 % of the time and blocks an immediate loss only about half the time |
| Normal | 6 | 300 ms | Always takes a win and blocks an immediate loss |
| Strong | unlimited | 1000 ms | Always takes a win and blocks an immediate loss |

A column is shown as *Win n* or *Loss n* only when the search proved it by reaching the end of the game. A value cut off at the depth or time limit is shown as a score, never as a win or loss.

## Verification

- The bitboard win check is compared with a plain two-dimensional implementation over random games.
- On 4 × 4, 5 × 4 and 4 × 5, the full search agrees with an unmemoised minimax.
- Tactical tests on 7 × 6: take an immediate win, block an immediate loss, and find a double threat.
