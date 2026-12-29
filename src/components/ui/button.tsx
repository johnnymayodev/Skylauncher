import { Button as ButtonPrimitive } from "@base-ui/react/button";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex h-10 shrink-0 items-center justify-center rounded-lg border border-transparent px-4 text-sm font-medium whitespace-nowrap outline-none select-none focus-visible:ring-3 focus-visible:ring-ring aria-disabled:opacity-60",
  {
    variants: {
      variant: {
        default:
          "bg-primary text-primary-foreground hover:not-aria-disabled:bg-primary/80",
        outline: "border-border hover:not-aria-disabled:bg-muted",
        ghost:
          "text-muted-foreground hover:not-aria-disabled:bg-muted hover:not-aria-disabled:text-foreground aria-[current]:text-foreground",
      },
    },
    defaultVariants: { variant: "default" },
  },
);

export function Button({
  className,
  variant,
  ...props
}: ButtonPrimitive.Props & VariantProps<typeof buttonVariants>) {
  return (
    <ButtonPrimitive
      // Keep keyboard focus in place while an action is running.
      focusableWhenDisabled
      className={cn(buttonVariants({ variant }), className)}
      {...props}
    />
  );
}
