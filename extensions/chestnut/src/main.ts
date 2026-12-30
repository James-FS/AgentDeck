import type { Extension } from '../types'

export default {
  commands: {
    async show(ctx) {
      await ctx.views.open('buddy', null)
    }
  },
  async onRequest(ctx, _view, message) {
    if (message !== 'summary') throw new Error('Unknown request')
    return ctx.activity.summary()
  }
} satisfies Extension
