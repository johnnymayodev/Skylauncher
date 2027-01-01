import { Button as ButtonPrimitive } from "@base-ui/react/button";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex shrink-0 items-center justify-center rounded-md border border-transparent text-sm font-medium whitespace-nowrap outline-none select-none focus-visible:ring-3 focus-visible:ring-ring aria-disabled:opacity-60",
  {
    variants: {
      variant: {
        default:
          "bg-primary text-primary-foreground hover:not-aria-disabled:bg-primary/80",
        secondary: "bg-muted hover:not-aria-disabled:bg-muted/70",
        ghost:
          "text-muted-foreground hover:not-aria-disabled:bg-muted hover:not-aria-disabled:text-foreground aria-[current]:text-foreground",
        destructive:
          "bg-destructive text-primary-foreground hover:not-aria-disabled:bg-destructive/85",
      },
      size: {
        default: "h-10 px-4",
        sm: "h-8 px-3",
        // As wide as its longest label, so that it stays in place when that changes.
        lg: "h-12 min-w-40 px-5 text-base",
      },
    },
    defaultVariants: { variant: "default", size: "default" },
  },
);

export function Button({
  className,
  variant,
  size,
  ...props
}: ButtonPrimitive.Props & VariantProps<typeof buttonVariants>) {
  return (
    <ButtonPrimitive
      // Keep keyboard focus in place while an action is running.
      focusableWhenDisabled
      className={cn(buttonVariants({ variant, size }), className)}
      {...props}
    />
  );
}
