# P7-11 增量复核：P7-10 性能修复与最终打包

**结论：PASS WITH NOTES。** P7-10 的两项实现修复与最终冻结源码打包通过独立复核，未发现新增 Blocker、Major 或 Minor。Q1 可按“正常稳定窗口”口径建议通过，早期瞬态 426.21 MiB 必须保留并提交产品负责人确认。若产品负责人采用“全部启动/运行采样点均不超过 420 MiB”的口径，则 Q1 仍需继续优化并复测。

## 1. 基线与增量范围

- 审查工作树为 D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie，分支 cindy/proud-ritchie，HEAD ac7c4e06488a0f30efcd01a88adc2e34f8838e13。开始与结束时 Git 状态及已跟踪差异一致，仅新增本报告。
- 以上一轮独立核对的 99 项源码指纹为基线，只有 src-tauri/src/main.rs 与 src/features/resources/Skills.vue 变化，其余 97 项哈希不变。P7-10 声明的三份变更文件（另含 src/tests/unit/skills.spec.ts）哈希与当前文件一致。测试目录其他文件的修改时间早于本轮，未发现越界实现改动。
- src/generated/bindings.ts 保持 8CC474ED59D80100C96ED78B268F618CFC66CC72BCC99BC754A164F503B3B42F。Cargo.toml 与 Cargo.lock 未变，源码 src-tauri/target 不存在。

## 2. M1：Windows GUI 子系统

- main.rs:1 使用 cfg_attr(all(windows, not(test)), windows_subsystem = "windows")。它只改变非测试 Windows 产品的子系统，保留测试构建的控制台行为。
- 独立解析 PE Optional Header，核对最终产物 AgentDeck.exe、P7-10 隔离 fixture 与 developer 的 debug 文件，均为 x64 PE32+、子系统 2（Windows GUI）。安装器 AgentDeck-Setup.exe 为子系统 3（控制台），符合安装器预期。
- 独立复跑 cargo fmt --check、cargo test --offline --locked，全部退出 0，Rust 116/116 通过，测试 bin 路径与 log 一致。独立 cargo build --offline --locked 也退出 0，新构建的非测试 debug exe 为子系统 2，复核的测试 harness 为子系统 3，说明 not(test) 条件确实生效。
- main.rs 的 --export 分支在 desktop::run 之前退出，未受窗口子系统改动影响。核对 developer 隔离导出 bindings-export-check.ts 与仓库 bindings.ts 的 SHA-256 同为 8CC474ED…B42F，export 退出码为 0。

## 3. M2：Skills 数据可用优化

- Skills.vue:271–291 的 discover('open') 现在只请求 listAgents，再执行 load(0, props.target)，不再调用 refreshSkills。commands/mod.rs:166–170 的 list_agents 调用 resources::initialize。该函数仅在 skill_snapshot 完全未初始化时执行首次发现并写入快照，首次空索引仍可建立，之后再打开不会反复全量扫描。
- 手动刷新按钮仍调用 discover('refresh')，登记、重建分别保留原命令。desktop.resources 监听仍触发 listAgents 与 load，文件和手动操作的资源事件仍可刷新页面。既有筛选、详情选择、草稿保护与筛选条件 watch 未被改写。
- 现有测试验证挂载时只请求 list_agents/list_resources/get_resource，不调用 refresh_skills，手动刷新仍调用一次 refresh_skills，筛选、分页与偏好动作保持。新增回归明确验证显示已有索引且不发起挂载全量刷新。独立运行 vue-tsc、Vitest 104/104 和 Vite 生产构建均退出 0。developer 的 Playwright P1 29/29 退出 0 日志已核对，本轮未重新启动浏览器。

## 4. 最终冻结源码产物

最终目录：work/p7-2c-pack-20261226/build-20261226-194513-4690/。独立计算三件产物大小与哈希，全部匹配 artifacts.csv、打包日志及结果说明，均严格小于 30,000,000 B。

| 产物 | 字节 | SHA-256 |
| --- | ---: | --- |
| AgentDeck.exe | 17,995,264 | 885EC032510D9A968E376D8CA3A574E01C694A4482A30450F97C86D294749300 |
| AgentDeck-Setup.exe | 18,240,000 | 94AEC23BEA8176D8220F4FC1A64215C4A36D7A1452B08C323B6F300DAE0481E3 |
| AgentDeck-Portable.zip | 6,390,255 | E156F9E0069714E3F7905C45DDD5EB489575A4DC6240B449042EFEB56800B4FF |

- 重新枚举并核对前端 37、后端 60、打包 2，共 99 项清单与 release-source-snapshot.csv、输入 SHA-256 清单，当前源码与登记哈希完全一致，drift=0。59 个后端编译副本与源码哈希一致；快照配置仅把发行覆盖设为 dev.agentdeck.app、LOCALDATA/AgentDeck 与 ../dist，并去除 devUrl，开发 tauri.conf.json 未改。
- 旧目录的 verify/Installed 与 verify/Portable 均只有 AgentDeck.exe，哈希等于 Release。另行把最终 Setup 与 ZIP 复制到 work/p7-11-review-20261226/payload-probe/，调用原打包校验函数对副本隔离安装和解压。两路载荷均只有 AgentDeck.exe，SHA-256 同为 885EC032…49300。未启动生产 exe。
- 打包日志记录安装器实际副本 setup.cpp 的 SHA-256 为 C477E362…9459，与当前源码和快照副本一致。

## 5. 性能原始数据独立重算

独立读取 work/p7-10-perf-20261226/run-Yqkqkj 的 JSONL 原始记录，从头求和进程树工作集、CPU 时间、启动、搜索、路由和文件监听样本，未调用 developer 的汇总脚本。测试文件哈希为 BDC2499B09043C86B7208D1ECC8565990BAF6E9880837D42D63876FADF147718，与 fixture-exe.sha256.txt 一致。原始记录包含 1200 个合成 Skill、1 条合成用量会话。

| 指标 | 独立重算 | 门槛与判断 |
| --- | --- | --- |
| 冷启动至可操作 | 1389.39 / 1441.48 / 1491.61 ms，max 1491.61 | ≤4000 ms 通过，隔离隐藏窗口与 CDP 含测试开销 |
| 正常窗口稳定工作集 | idle-start/idle-end 六点 max 409.62 MiB | 按稳定窗口口径 ≤420 MiB 通过 |
| 早期开窗瞬态 | open+4s 为 426.21 / 425.92 / 417.31 MiB | 最高超 420 MiB 6.21 MiB，须披露并裁定口径 |
| 关窗常驻 | 29.93 / 29.75 / 30.97 MiB | 低于 80 MiB |
| 空闲 CPU | 30s 三轮 max 0.06166%（整机 16 逻辑核） | ≤0.5% 通过 |
| 已索引搜索 | 128 次 max 9.40 ms | ≤100 ms 通过 |
| 页面数据可用 | 20 样本 max 59.1 ms，Skills 五轮 max 59.1 ms | ≤150 ms 通过，M2 阻塞已消除 |
| 文件变化至界面更新 | 5 次 max 1392.38 ms | ≤2000 ms 通过 |
| 真实托盘唤起 | 未测得（0x80004005） | 未运行，不能判通过 |

- 9 个开窗采样的工作集之和与原始进程列表一致，6 个 WebView2 子进程全部在应用进程树下，conhost 为 0。早晚期差值来自 WebView2：应用本体约 29.5–29.8 MiB，WebView2 之和高点 396.51 MiB，下一稳定点降至 373.16 MiB。早期高点不是测试 shell 或控制台残留。
- 每个 CPU 样本均从前后两次进程 CPU tick 重算，与 elapsed、0.062% 等记录吻合；lostPids 与 addedPids 均为空。路由、搜索、文件和启动的原始样本数量及统计与 stats.json 一致。
- P7-10 在 idle-start（页面可操作约 8 秒）和 idle-end 取样，前者距 open+4s 实测 4.07–4.09 秒。P0 的 measure.ps1 原口径是在启动后 6 秒采样，因此 P7-10 的稳定窗口读数与 P0 的“正常窗口”采样时点可比。早期 4 秒点确实是瞬态，但结果说明已经如实写明其超线，没有把它写成稳定值或全部样本通过。

## 6. Q1 裁定建议

- **按正式“正常稳定窗口”口径，可以建议判定 Q1 通过。** 六点稳定值最高 409.62 MiB，无 conhost，进程树统计复算一致，与 P0 的稳定采样方法一致。
- **不能写成无条件通过或“所有采样点均≤420 MiB”。** 页面可操作后 4 秒的早期峰值为 426.21 MiB，且该值由 6 个真实 WebView2 子进程构成。若产品口径是任何运行时刻都受 420 MiB 约束，则该早期点明确不通过。
- 建议 Lead 在验收记录中明确“正常稳定窗口”的采样定义，并请产品负责人确认是否接受这一稳定口径及早期瞬态说明。如果产品负责人不确认稳定口径，应继续优化 WebView2 早期工作集或设定明确瞬态预算，再复测确认，不能用稳定窗口数值替代全时段判定。本报告只给出审查建议，不代替产品负责人裁定。

## 7. 证据范围与残余 Notes

- P7-10-N1（验收裁定）：Q1 稳定窗口与早期瞬态如上所述，另真实托盘唤起未测。该测试二进制为 Release 优化加隔离 debug 能力的 fixture，不等同最终生产载荷，未验证真实标准数据目录、真实客户端目录、真实 HKCU 或真实托盘交互。
- P7-10-N2（记录完整性）：P7-2c 的 release-source-snapshot.csv 中 packaging 两行的 SnapshotSHA256 列为空。其他列、输入清单和实际副本哈希均一致，packaging.log 也记录了安装器副本匹配。这是审计 CSV 的摘要字段遗漏，不影响交付或验证结论。

独立证据位于 work/p7-11-review-20261226/，包含 check-frozen.log、snapshot 校验日志、PE 解析、Rust 与前端日志及退出码、recompute-perf.log 与 perf-independent-summary.json、物理内存组成与采样间隔、前后 Git 状态。

本轮只读，不修改被审实现、Lead 文档或 design.md，不覆盖旧证据；未启动生产 AgentDeck.exe，未访问外部网络或真实用户目录/注册表，未操作前台键盘；未提交、推送或清理工作树；未写入源码 src-tauri/target。
