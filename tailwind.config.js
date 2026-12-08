/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        ink: {
          950: "#08090B",
          900: "#0C0D10",
          850: "#101216",
          800: "#15171C",
          700: "#1D2027",
          600: "#2A2E37",
          500: "#3B404C",
        },
        mist: {
          100: "#F4F5F7",
          200: "#D9DCE3",
          300: "#B3B8C4",
          400: "#8A909E",
          500: "#666C79",
        },
        citrus: {
          300: "#E6FB8E",
          400: "#D8F36B",
          500: "#C6E84F",
          600: "#A8C93A",
        },
        signal: {
          danger: "#FF6B6B",
          warn: "#F5C451",
          ok: "#7DE2A8",
          info: "#8DA6FF",
        },
      },
      fontFamily: {
        sans: [
          "Segoe UI Variable Text",
          "Segoe UI",
          "Inter",
          "system-ui",
          "sans-serif",
        ],
        display: [
          "Segoe UI Variable Display",
          "Segoe UI Semibold",
          "Segoe UI",
          "system-ui",
          "sans-serif",
        ],
        mono: ["Cascadia Code", "JetBrains Mono", "Consolas", "monospace"],
      },
      fontSize: {
        "2xs": ["10px", { lineHeight: "14px", letterSpacing: "0.04em" }],
      },
      borderRadius: {
        xl2: "18px",
      },
      boxShadow: {
        panel: "0 24px 80px -20px rgba(0,0,0,0.85), 0 0 0 1px rgba(255,255,255,0.06)",
        glow: "0 0 0 1px rgba(216,243,107,0.25), 0 8px 32px -12px rgba(216,243,107,0.25)",
      },
      keyframes: {
        "fade-up": {
          "0%": { opacity: "0", transform: "translateY(6px)" },
          "100%": { opacity: "1", transform: "translateY(0)" },
        },
        "pulse-ring": {
          "0%": { transform: "scale(0.9)", opacity: "0.7" },
          "70%": { transform: "scale(1.5)", opacity: "0" },
          "100%": { opacity: "0" },
        },
        shimmer: {
          "0%": { backgroundPosition: "-200% 0" },
          "100%": { backgroundPosition: "200% 0" },
        },
      },
      animation: {
        "fade-up": "fade-up 180ms ease-out both",
        "pulse-ring": "pulse-ring 1.8s cubic-bezier(0.2,0.6,0.35,1) infinite",
        shimmer: "shimmer 1.6s linear infinite",
      },
    },
  },
  plugins: [],
};
