/** @type {import('tailwindcss').Config} */
module.exports = {
  darkMode: "class",
  content: ["./index.html", "./tray.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        studio: {
          canvas: "rgb(var(--studio-canvas) / <alpha-value>)",
          panel: "rgb(var(--studio-panel) / <alpha-value>)",
          surface: "rgb(var(--studio-surface) / <alpha-value>)",
          elevated: "rgb(var(--studio-elevated) / <alpha-value>)",
          border: "rgb(var(--studio-border) / <alpha-value>)",
          borderStrong: "rgb(var(--studio-border-strong) / <alpha-value>)",
          text: "rgb(var(--studio-text) / <alpha-value>)",
          muted: "rgb(var(--studio-muted) / <alpha-value>)",
          subtle: "rgb(var(--studio-subtle) / <alpha-value>)",
          accent: "rgb(var(--studio-accent) / <alpha-value>)",
          accentHover: "rgb(var(--studio-accent-hover) / <alpha-value>)",
          accentInk: "rgb(var(--studio-accent-ink) / <alpha-value>)",
          emerald: "#10B981",
          amber: "#F59E0B",
          crimson: "#EF4444",
        },
      },
      fontFamily: {
        sans: ["Heebo", "Inter", "system-ui", "-apple-system", "sans-serif"],
        mono: ["JetBrains Mono", "Fira Code", "Consolas", "monospace"],
      },
    },
  },
  plugins: [],
};
