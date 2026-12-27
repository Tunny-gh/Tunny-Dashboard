# Windows CI dependency optimization

## Recommendation

Keep level 2 for external dependencies for now. With the existing profile
and an exact cache hit, the median of three regular Windows PR jobs was
4:34. Lowering the level for every dependency reduced fresh build time but
did not establish a repeatable improvement for PRs that reuse dependencies.

In round 1, setting all dependencies to level 1 saved 1:59 on a fresh pass
(14:20 to 12:21, about 14%). With dependencies available, it took 3:38
against 3:35 for level 2. The numerical subset finished a fresh pass in
8:48 but increased the repeat pass to 5:22. Turning off all dependency
optimization made the numerical tests especially slow.

The sample is small. Hardware and contention on hosted runners vary.
Small differences in individual jobs are inconclusive.

## Production workflow after #352

These timings include runner setup and cache transfers. All runs used
[the merged workspace](https://github.com/Tunny-gh/Tunny-Dashboard/commit/8db7734d8c4d21181e6a7c4e5864f4d2966f0572)
with Rust 1.101.0. The measurement PR initially added only a separate workflow.

| Windows job | Cargo cache | Build and test step | Job |
| --- | --- | ---: | ---: |
| [First main push](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52104433864/job/161112727133) | Partial | 18:45 | 20:17 |
| [Same main commit, second attempt](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52104433864/job/161120453247) | Exact | Skipped | 1:14 |
| [PR run 1](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52106859685/job/161120546989) | Exact | 4:22 | 5:37 |
| [PR run 2](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52109116718/job/161127725015) | Exact | 3:29 | 4:28 |
| [PR run 3](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52111610723/job/161135701386) | Exact | 3:32 | 4:34 |

The exact hit restored about 1,168 MB on Windows. On the second main attempt
the [Linux job](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52104433864/job/161120453487)
ran formatting and skipped Clippy in 27 seconds. All three PR runs compiled all six
workspace packages and ran the full suite.

## Controlled comparison

Each job started on a fresh four-vCPU Windows runner with LightGBM
4.6.0 and no restored Cargo cache. The first pass included dependency
compilation. The second pass retained compiled dependencies and removed
only workspace artifacts. The two passes measured the same test suite
on the same machine. Different jobs used different machines.

Times are minutes and seconds. Build is Cargo's reported duration, tests
are estimated from log timestamps, and total is the GitHub step duration
including command startup. Totals exclude runner setup and cache transfers.

| External dependency profile | Round | AMD EPYC | Fresh build | Tests | Fresh total | Rebuild | Tests | Reuse total |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Existing (2)](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52106859839/job/161120546968) | 1 | 9V74 | 12:49 | 1:29 | 14:20 | 2:11 | 1:24 | 3:35 |
| [All 1](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52106859839/job/161120546802) | 1 | 9V74 | 10:36 | 1:38 | 12:21 | 1:53 | 1:44 | 3:38 |
| [All 0](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52106859839/job/161120546818) | 1 | 7763 | 6:42 | 15:09 | 21:53 | 2:31 | 14:37 | 17:09 |
| [Numerical](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52106859839/job/161120546602) | 1 | 9V45 | 4:44 | 4:03 | 8:48 | 1:31 | 3:51 | 5:22 |
| [All 1](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52109116782/job/161127725120) | 2 | 9V74 | 10:39 | 1:46 | 12:26 | 1:56 | 2:02 | 3:58 |
| [Graphics on 1](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52109116782/job/161127725121) | 2 | 7763 | 13:01 | 2:00 | 15:03 | 2:30 | 2:00 | 4:30 |
| [Matrix](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52109116782/job/161127725240) | 2 | 9V74 | 6:15 | 4:16 | 10:32 | 1:52 | 4:07 | 6:00 |
| [GP](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52109116782/job/161127724784) | 2 | 7763 | 7:13 | 4:38 | 11:53 | 2:27 | 4:12 | 6:40 |
| [Graphics on 2](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52111610719/job/161135700909) | 3 | 9V45 | 8:46 | 1:11 | 9:58 | 1:54 | 1:14 | 3:09 |

All 18 test passes in the table produced the same named outcomes as #352
(1,345 passed and 13 ignored). The table includes completed pairs as of
13:11 UTC. In round 3, the [other graphics run](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52111610719/job/161135700490)
and the [additional baseline](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52111610719/job/161135700604)
had each already spent over 15 minutes on their first pass. The 9:58
graphics result alone overstates the expected benefit.

The existing profile uses level 2 for external dependencies. All 0 and
All 1 change this default for CI only. Workspace settings stay fixed.

- Numerical uses 0 except for `egobox-moe`, `egobox-gp`, `ndarray`, `faer`
  and `linfa-clustering` at 1. Matrix adds `matrixmultiply` at 1.
- GP uses 0 with `egobox-moe` at 1 and `egobox-gp`, `ndarray` and
  `matrixmultiply` at 2.
- Graphics sets `naga`, `wgpu-core`, `wgpu-hal`, `vello_cpu`, `egui` and
  `eframe` to 0 and leaves other dependencies at the indicated level.

## Reproduction

The temporary workflows record the exact overrides for
[round 1](https://github.com/Tunny-gh/Tunny-Dashboard/blob/a3910f2c0d5754ac2d2c463b0295da10f0406dca/.github/workflows/measure-ci.yml),
[round 2](https://github.com/Tunny-gh/Tunny-Dashboard/blob/7613fe022ac8175bf67f1a4a451056c93249da55/.github/workflows/measure-ci.yml)
and [round 3](https://github.com/Tunny-gh/Tunny-Dashboard/blob/a7844777f5b4857edc1d498c1a9ab134dd775788/.github/workflows/measure-ci.yml).
To repeat a case, start from the merged workspace above in a disposable
checkout, apply the corresponding override to the root manifest, provision
LightGBM, and run the following commands in a fresh target directory.

```sh
cargo test --workspace --locked --profile ci-test --timings
cargo clean --profile ci-test --locked -p tdashboard-study -p tdashboard-io -p tdashboard-analysis -p tdashboard-optimization-runner -p tdashboard-mcp -p tunny-dashboard
cargo test --workspace --locked --profile ci-test --timings
```
