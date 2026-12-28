import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'

// 新工程（src/）自己的单元测试配置。旧工程用仓库根的 vitest.config.ts
// （include: tests/**/*.test.ts），两者互不影响。
export default defineConfig({
  plugins: [vue()],
  test: {
    environment: 'jsdom',
    include: ['tests/unit/**/*.spec.ts'],
    restoreMocks: true,
  },
})
