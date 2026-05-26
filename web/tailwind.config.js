/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  theme: {
    extend: {
      colors: {
        brand: '#9945FF',
        'brand-dark': '#7c37d6',
        danger: '#ef4444',
        warning: '#f59e0b',
        success: '#22c55e',
        surface: '#0f1117',
        'surface-2': '#1a1d27',
        'surface-3': '#22263a',
        border: '#2e3347',
      },
      fontFamily: {
        mono: ['ui-monospace', 'Consolas', 'monospace'],
      },
    },
  },
  plugins: [],
}
