module.exports = {
  packagerConfig: {
    executableName: 'AgentDeck',
    icon: 'web/favicon.ico',
    asar: true,
    extraResource: ['web'],
    ignore: [/^\/web(?:\/|$)/],
  },
  plugins: [{ name: '@electron-forge/plugin-auto-unpack-natives', config: {} }],
  makers: [{
    name: '@electron-forge/maker-squirrel',
    config: {
      name: 'AgentDeckDesktop',
      setupExe: 'AgentDeck-Setup-x64.exe',
      setupIcon: 'web/favicon.ico',
      noMsi: true,
    },
  }],
};
