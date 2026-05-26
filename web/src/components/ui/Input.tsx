import { type InputHTMLAttributes, forwardRef } from 'react'
import { clsx } from 'clsx'

interface InputProps extends InputHTMLAttributes<HTMLInputElement> {
  label?: string
  error?: string
}

export const Input = forwardRef<HTMLInputElement, InputProps>(
  ({ label, error, className, ...rest }, ref) => (
    <label className="flex flex-col gap-1">
      {label && <span className="text-xs text-gray-400">{label}</span>}
      <input
        ref={ref}
        className={clsx(
          'bg-surface-3 border border-border rounded px-3 py-1.5 text-sm text-gray-200',
          'placeholder-gray-600 focus:outline-none focus:border-brand transition-colors',
          error && 'border-red-500',
          className,
        )}
        {...rest}
      />
      {error && <span className="text-xs text-red-400">{error}</span>}
    </label>
  ),
)
Input.displayName = 'Input'

export function Select({
  label,
  children,
  ...rest
}: React.SelectHTMLAttributes<HTMLSelectElement> & { label?: string }) {
  return (
    <label className="flex flex-col gap-1">
      {label && <span className="text-xs text-gray-400">{label}</span>}
      <select
        className="bg-surface-3 border border-border rounded px-3 py-1.5 text-sm text-gray-200 focus:outline-none focus:border-brand"
        {...rest}
      >
        {children}
      </select>
    </label>
  )
}

export function Toggle({
  label,
  checked,
  onChange,
}: {
  label: string
  checked: boolean
  onChange: (v: boolean) => void
}) {
  return (
    <label className="flex items-center gap-2 cursor-pointer select-none">
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={() => onChange(!checked)}
        className={clsx(
          'relative inline-flex w-9 h-5 rounded-full transition-colors',
          checked ? 'bg-brand' : 'bg-surface-3 border border-border',
        )}
      >
        <span
          className={clsx(
            'absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-white shadow transition-transform',
            checked && 'translate-x-4',
          )}
        />
      </button>
      <span className="text-sm text-gray-300">{label}</span>
    </label>
  )
}
