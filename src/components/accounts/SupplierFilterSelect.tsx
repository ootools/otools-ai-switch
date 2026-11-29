import { ChevronDown } from "lucide-react";

export const supplierFilterClassName = "inline-flex h-8 min-w-0 shrink-0 items-center gap-1.5 rounded-lg border border-stone-200/80 bg-stone-50 px-2.5 text-[12px] font-medium text-stone-700 motion-control hover:bg-stone-100 focus-within:ring-2 focus-within:ring-blue-400";

type SupplierFilterSelectProps = {
  ariaLabel: string;
  label: string;
  value: string;
  options: ReadonlyArray<{ value: string; label: string }>;
  onChange: (value: string) => void;
};

/** Compact, consistently sized type/provider conditions; native select keeps keyboard support. */
export function SupplierFilterSelect({ ariaLabel, label, value, options, onChange }: SupplierFilterSelectProps) {
  return (
    <label className={`${supplierFilterClassName} relative max-w-48 pr-7`}>
      <span className="shrink-0 text-stone-500">{label}：</span>
      <select
        aria-label={ariaLabel}
        className="min-w-0 max-w-32 cursor-pointer appearance-none truncate border-0 bg-transparent py-1 pr-0 text-[12px] font-medium text-stone-700 outline-none"
        onChange={(event) => onChange(event.target.value)}
        value={value}
      >
        {options.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}
      </select>
      <ChevronDown aria-hidden="true" className="pointer-events-none absolute right-2.5 h-3 w-3 text-stone-400" />
    </label>
  );
}
