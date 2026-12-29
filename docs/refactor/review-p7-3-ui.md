# P7-5 独立审查：P7-3 设置页与 Windows 打包校验

**结论：PASS WITH NOTES。** P7-3 的设置页集成和打包校验达到本轮范围。发现 2 项 Minor，无新增 Blocker 或 Major。本结论覆盖 F37 的隔离验签与暂存、F38 的数据包界面、F53 的打包校验函数。最终 Release 集成产物与 F37 生产更新路径仍待验收。

## 基线与 P6 回归

- 在 proud-ritchie 工作树审查。分支 cindy/proud-ritchie，HEAD ac7c4e06488a0f30efcd01a88adc2e34f8838e13。新工程与多份交付仍处于未跟踪状态，Git 的已跟踪 diff 仅显示既有 .gitignore 修改。逐项使用阶段清单与实物进行比较。
- P7-3 声明的七份文件均匹配交付 SHA-256：设置页及三个组件、翻译、desktop.spec.ts、packaging.ps1。复核了设置页的组件接入与浏览器/原生分流，以及相对于 P7-2 的打包流程新增检查。setup.cpp 和打包 README 匹配 P7-2 哈希。
- bindings.ts SHA-256 为 8CC474ED59D80100C96ED78B268F618CFC66CC72BCC99BC754A164F503B3B42F。Cargo.toml、Cargo.lock 和 P7-1b 的四份 Rust 源码匹配既有审查哈希。其余 Rust 源码匹配 P7-2 后端快照。复用 P7-1b 的独立 Rust 测试 116/116。
- P6-4 归档的 26 个前端文件中，22 个哈希相同。其余四个为已知改动的 App.vue、translations.ts、Settings.vue、desktop.spec.ts。App.vue 哈希与 P6 修复后的版本一致。设置页保留后台采集、自启动、额度、维护和导航。两项 P6 回归与其余桌面测试通过：自启动写入失败后复选框恢复到实际状态，托盘语言错误在总览显示且下次语言同步成功后清除。

## F37：更新

- AppUpdate.vue:17–39、46–69 区分离线、当前版本最新、尚未验签的候选、已验证的版本和已暂存结果。只有成功预览后才显示确认按钮。预览展示版本、摘要、字节数和修订标识，确认把该修订传给后端。update.rs:134–185 在暂存前重新验签、核对载荷摘要与修订。
- 静态核对全部 UpdateError 中英文映射，含 SourceIo、SourceTooLarge、MissingSignature、InvalidSignature、IntegrityMismatch、PreviewChanged。前端复跑覆盖候选到暂存、离线、当前、两个源错误以及签名拒绝。成功文案明确已暂存等待安装。
- 生产更新仍是既有验收缺口。update.rs:57–62 只为配置隔离根的 debug 提供更新源，Release 检查固定离线。生产源、生产签名、更新安装和替换程序仍需独立验收。

## F38：数据包

- DataPackages.vue:20–48、107–116 使用返回的实际文件清单与设置、资源偏好数量生成导出预览，并按后端返回的原始 JSON 下载。PackageContents.vue:10–22 将实际文件及动作和参考计数分开。导入预览的 summary 源自包内声明，界面仅展示参考数字。最终库项与偏好写入数量取成功响应。
- DataPackages.vue:50–100、118–139 对所选 JSON 预检大小并读取，预览展示四类偏好计数、主题与语言、托管文档及四种导入动作（新增、ID 冲突、名称冲突、目录冲突）。导出清单另有 Included 标签。确认发送同一 JSON、当前设置及最新预览修订。PreviewChanged 清除旧预览、自动重新预览并等待用户再次确认。导入成功才应用返回设置并调用 readState。commands/mod.rs:848–863 发出资源事件，App.vue:72 处理资源和总览刷新。预览及成功状态均有凭据重绑提示。
- 两种语言均覆盖全部 PackageError（含 LibraryIo）和本地文件读取、IPC 失败消息。UnsafeEntry、TooLarge、LibraryIo 的提示给出检查范围。既有的库项级诊断不足仍存在，参见 P7-1b-m1。
- Vue 模板显示包条目名称、白名单相对文件名和动作。所选文件正文与导出 JSON 用于 IPC 或显式保存，未发现将正文、原始错误响应或凭据输出到新增界面或日志的路径。明文及摘要无法认证来源的说明完整，文档中手写秘密的过滤限制见 P7-5-m1。

## F53：Windows 打包

- packaging.ps1:27–68、81–139 记录三组输入 SHA-256，校验复制出的 Rust 后端快照，然后改写快照中的发行配置。前端构建后与打包结束前检查工作树输入漂移。Cargo 以 --offline --locked 构建，输出 target 指向 work 下独立目录。入口、结束均检查开发目录的 src-tauri/target。
- 两种包分别执行严格小于 30,000,000 B 的预算检查，再运行 Setup 的绝对路径隔离提取和 ZIP 解压。两处检查目录仅有 AgentDeck.exe 且 SHA-256 均等于 Release，然后输出 artifacts.csv。setup.cpp 的显式安装路径直接解包，不启动载荷。脚本沿用工作树内已安装的 Vite，未新增下载步骤。
- 独立校验先核对 P7-2 三件原始产物的大小及哈希，再使用副本运行当前脚本的校验函数。有效载荷通过。Setup 载荷哈希不符、ZIP 单独不符、恰为 30,000,000 B、输入漂移及源 target 存在全部被拒绝。还在隔离树直接调用脚本入口，验证 work 之外的输出路径和已有源 target 均使脚本在构建前退出。结果支持 developer 的 dry-run 结论。
- 当前仍是 P7-2 旧产物，P7-1b 后端和 P7-3 前端尚未重打包。未启动生产 AgentDeck.exe，未动态验证安装版与便携版的真实标准数据目录。

## 发现

### P7-5-m1 · Minor · F38 导出说明高估了凭据过滤能力

位置：src/app/translations.ts:27–28、387–388 与 src-tauri/src/library/portable.rs:107–152。设置页称数据包“不含凭据”，英文也作相同保证。实际白名单文档依然可以包含人工写入的秘密，现有启发式过滤无法保证识别，架构交付已明确披露。用户可能据此把含秘密的明文包当成可直接分享的文件。将两种语言的文案改为说明凭据存储和认证配置不包含在包内，并提示用户在导出前检查文档中的手写秘密。

### P7-5-m2 · Minor · 打包未比对交给编译器的安装器副本

位置：src-tauri/packaging.ps1:93–98、123–133。脚本复制 setup.cpp 后再次核对原目录输入，cl.exe 则读取运行目录中的副本。若编译使用的副本与原目录不一致，输入清单仍可通过，载荷哈希检查也只证明解包得到相同 exe。对实际参与编译的副本执行与登记哈希的比对，可补齐安装器输入的证据链。常规冻结工作树下未发现副本偏离。前端以构建前后哈希检测正常漂移，未验证能捕捉构建期间变化后又恢复的文件。

## 验证与隔离

| 检查 | 结果 |
| --- | --- |
| src/ 下 npx --no-install vue-tsc --noEmit | exit 0 |
| src/ 下 npx --no-install vitest run --configLoader runner --no-cache | exit 0，11 文件、103/103 |
| src/ 下 npx --no-install vite build --configLoader runner --outDir ../work/p7-5-review-20261226/dist | exit 0 |
| 验证打包函数与入口 | 函数探针 exit 0；入口两个负例均按预期 exit 1 |
| Playwright p1.spec.ts | 核对 developer 日志 29/29。为遵守本轮网络隔离约束，未重新启动 Web 服务器和浏览器 |
| Rust | 核对 P7-1b 独立结果 116/116，本次复用 |

环境为 Windows、PowerShell 7.7.1、Node v24.22.3、npm 12.2.3。npm 使用本地依赖与离线模式。Vite/Vitest 使用 runner，临时目录及缓存指向新增证据目录。只运行了带明确隔离路径的旧 Setup 副本。未访问网络、真实用户数据或注册表，未操作前台键盘。未提交、推送或清理工作树，未覆盖旧证据或写入 src-tauri/target。

独立证据位于 [work/p7-5-review-20261226](../../work/p7-5-review-20261226/)，含冻结哈希、前端退出码与日志、打包探针和前后工作树状态。


## P7-6 增量复核：P7-3b 修复与最终冻结源码打包

**结论：PASS。** P7-5-m1 和 P7-5-m2 均已闭合。最终三件 Windows x64 产物与登记哈希、冻结源码和隔离提取证据一致。无新增 Blocker、Major 或 Minor。

### 修复与改动范围

- **P7-5-m1 闭合。** translations.ts:27–28、387–388 的中英文说明将排除范围限定为凭据存储、原始认证配置等，并明确白名单文档可能含手写秘密、启发式过滤无法识别所有无标签秘密，提示用户在导出前检查文档。明文和来源认证限制仍有说明。
- **P7-5-m2 闭合。** packaging.ps1:85–95、123–131 在运行目录内使用登记的基准比较实际传给 cl.exe 的 setup.cpp。独立探针从脚本提取真实的 SHA-256 读取与比较语句，基准使用最终构建记录。副本原样通过，改动隔离副本后按预期拒绝。
- 对照 P7-5 的 89 项独立指纹，仅 translations.ts 和 packaging.ps1 变化。将这两处改动反向应用于审查副本后，字节哈希与 P7-5 记录一致。确认实际 diff 只修改双语说明和安装器源文件复制校验。源码、依赖和生成绑定的冻结清单复核见下。

### 最终发行产物与快照

构建目录为 work/p7-2b-pack-20261226/build-20261226-190024-1271/。独立统计三个实物的大小和 SHA-256，均匹配两份 artifacts.csv，且严格小于 30,000,000 B。

| 产物 | 字节 | SHA-256 |
| --- | ---: | --- |
| AgentDeck.exe | 17,995,264 | 0670AD65886903596D5677EBEB8829CFEEF6B30CB8ACD93C273A5419EF1058F2 |
| AgentDeck-Setup.exe | 18,240,000 | D2138A2A56F822659D7C97108FD15077546EC23090A1AE20660DF0D42A3C95CD |
| AgentDeck-Portable.zip | 6,390,216 | D68ABF99D66D9CA5565304697A2750B920B16B43E1D8311320C8A6D39A2887D0 |

- 核对本次包装日志及原有两路 verify 输出。另复制最终产物，在 P7-6 证据目录指定绝对安装路径运行 Setup 副本并解压 ZIP。每路均只提取出一个 AgentDeck.exe，SHA-256 与 Release 一致。
- 用当前打包规则重新枚举并计算 99 项源码哈希（前端 37、后端 60、打包 2），逐项与三份输入清单和 release-source-snapshot.csv 一致，无漂移或新增漏项。59 个后端非配置副本与登记哈希一致。发行配置覆盖安装标识 dev.agentdeck.app、标准目录路径 $LOCALDATA/AgentDeck 和 ../dist，并去除开发 devUrl。安装器实际编译副本匹配登记哈希。
- bindings.ts 仍为 8CC474ED59D80100C96ED78B268F618CFC66CC72BCC99BC754A164F503B3B42F。源码 src-tauri/target 不存在。

### 复跑与范围

- 在 src/ 以离线 npm 使用本地依赖独立复跑 npx --no-install vue-tsc --noEmit 和 npx --no-install vitest run --configLoader runner --no-cache，均 exit 0。103/103 用例、11 个文件，与 P7-5 一致。
- 独立 diff、源哈希、产物、提取和安装器输入守卫探针均 exit 0。核对 developer 的 Vite build、Playwright 29/29、最终打包、负例与审计退出码。未重新执行完整打包或 Playwright。
- 未启动生产 AgentDeck.exe。两种发行形态在真实标准数据目录的运行与 F37 生产更新路径仍需验收。未访问网络、真实用户目录和注册表，未提交、推送或清理。仅追加本章节并新增证据，未改 design.md、Lead 文档或被审实现，未覆盖旧证据。

[独立复核证据](../../work/p7-6-review-20261226/) 包含 recheck-diffs.log、snapshot-recheck.csv、recheck-release.log、前端日志和退出码、前后工作树状态。
