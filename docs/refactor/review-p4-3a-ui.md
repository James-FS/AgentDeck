# P4-3a 托管库 UI 独立审查

**结论：退回。** 主体 UI 流程和定向单测通过，但前端类型检查及生产构建均被一个冻结 UI 文件中的完整性缺口阻断。

## 冻结与边界

- `work/p4-3a-sol-20261224-1/frozen.csv`：验证后 5/5 项 SHA-256 匹配。
- 分支/HEAD：`cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`；`src-tauri/target` 不存在。未运行 Cargo，未修改被审实现或前端文件。
- 并行后端绑定状态：`src/generated/bindings.ts` 当前 SHA-256 为 `E58B685C26E0A276452EB7EBF802ACE4FB7F48CDACCF859724C96BB74CA9CCD5`，类型中已出现 `LibraryError::UnsupportedNetworkTransport`；该文件不在 Sol 冻结清单中，按任务边界不归因或修改并行后端改动。

## 阻断问题

`src/app/translations.ts:290-292` 的 `libraryError` 对字符串错误直接 `return errors[failure]`，但中英文 `libraryUi.errors` 都缺少新绑定类型 `UnsupportedNetworkTransport` 对应键。当前 `LibraryError` 已包含该 variant，导致 `vue-tsc` 报 TS7053：该联合类型不能作为 `errors` 对象索引，且明确指出缺少 `UnsupportedNetworkTransport`。因此 P4-1 全错误本地化契约未覆盖该新错误，前端类型检查与生产构建失败。

**最小修复**：在中英文 `libraryUi.errors` 增加 `UnsupportedNetworkTransport` 的明确文案，并加一个 translation 单测验证该错误可本地化；本轮未修改冻结文件。

## 独立验证

在 `src/` 执行，隔离 Vitest config/cache 和构建输出均位于 `work/review-p4-3a-luna-20261224-1/`：

- 定向 Vitest `library.spec.ts skills.spec.ts translations.spec.ts`：退出码 0，3 files / 27 tests passed。日志：`work/review-p4-3a-luna-20261224-1/vitest.log`。
- `npm.cmd exec -- vue-tsc --noEmit`：退出码 2，TS7053（上述缺键）。日志：`.../vue-tsc.log`。
- `npm.cmd run build -- --outDir <隔离 dist>`：退出码 2；构建前置 vue-tsc 同样因 TS7053 失败。日志：`.../build.log`。

## 已审查行为与未覆盖

静态核对确认：Library 页只有用户显式点击后才运行健康检查/修复；替换确认仅对 `IdenticalCopy`/`DifferentCopy` 打开，其他冲突通过错误呈现；Plugin 不提供分发；原生转托管/移入回收站均有显式确认，回收站失败经 `libraryError` 呈现。拖放限制为单目录路径并提供复制导入与原地登记指引。Skills 保留既有快照、比较、偏好及插件/项目入口。

未覆盖真实桌面 dragDrop 和真实回收站操作；本任务仅执行前端测试、类型检查和构建。
