/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        deck: {
          bg: "#0b0d12",
          surface: "#131722",
          card: "#1a2030",
          border: "#273044",
          accent: "#6366f1",
        },
      },
    },
  },
  plugins: [],
};
