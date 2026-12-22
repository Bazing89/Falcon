# Agent token use on eight PCB tasks

On 17 December 2026, Claude Sonnet 5.5 passed all eight tasks with both Falcon and KiCad. It used **56.3% fewer tokens in total with Falcon**. The median reduction per task was 25.4%.

| Task | With Falcon | With KiCad |
| --- | ---: | ---: |
| 01 · Create a library part | 36,073 | 48,855 |
| 02 · Design a board | 131,162 | 926,352 |
| 03 · Check fabrication files | 23,157 | 16,931 |
| 04 · Design a second board | 589,201 | 782,289 |
| 05 · Run a simulation | 27,907 | 28,354 |
| 06 · Route a board | 45,572 | 214,841 |
| 07 · Configure a board | 78,506 | 70,070 |
| 08 · Review a design | 89,137 | 246,954 |
| **Total tokens** | **1,020,715** | **2,334,646** |

The two board designs account for 75% of the savings. Falcon used more tokens on the fabrication check and board setup. On the four tasks where both tools stayed below 100,000 tokens, Falcon used 0.9% more tokens in total.

## How we measured

Seven authors in separate Sonnet 5.5 sessions each prepared five new tasks. We drew two design tasks and one from each other workflow at random before starting the runs. Both tools got the same inputs, their own guides and the same five host tools. Falcon also exposed its default MCP interface. We tested a Falcon development build and KiCad 10.0.7 on macOS. The agent worked on project files. This run did not measure editing a live board with `--attach`.

We ran each task once per tool in a fresh session, with a $6 budget and a 30-minute limit. Each tool went first on four tasks. All 16 attempts counted, including tool errors. Both sides met the same grading criteria. We also checked the four board designs against fresh KiCad exports. Copper, outline and drill geometry matched in all 18 file comparisons.

The totals include input, cache writes, cache reads and output across all billed models. We checked all 16 usage records. Cache reads accounted for 1,094,606 of the 1,313,931 tokens saved. Providers price token types differently, so the change in cost can differ from the change in token count.

This sample covers seven workflows with only one or two tasks each. On an earlier build and a different 28-task sample, Falcon passed 26 tasks and KiCad passed 27. Across the 26 both passed, Falcon used 26.9% fewer tokens in total. Neither percentage predicts the savings on a particular board.

The [measurement record](../../site/measured.json) identifies the frozen test plan. The Falcon executable’s SHA-256 was `421c2f1e19008354d38e225b7455c4956f796a47744206cb1cb138b5a8ba1056`.
