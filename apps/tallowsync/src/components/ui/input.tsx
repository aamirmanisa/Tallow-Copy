import * as React from "react";
import { cn } from "@/lib/utils";

const Input = React.forwardRef<
  HTMLInputElement,
  React.InputHTMLAttributes<HTMLInputElement>
>(({ className, type, ...props }, ref) => (
  <input
    type={type}
    className={cn(
      "flex h-9 w-full rounded-md border px-3 py-1 text-sm shadow-sm transition-colors file:border-0 file:bg-transparent file:text-sm file:font-medium focus-visible:outline-none focus-visible:ring-1 disabled:cursor-not-allowed disabled:opacity-50",
      className
    )}
    style={{
      borderColor: "var(--border)",
      background: "var(--surface-card)",
      color: "var(--text-primary)",
      // placeholder and ring handled via globals or inline
    }}
    ref={ref}
    {...props}
  />
));
Input.displayName = "Input";

export { Input };
