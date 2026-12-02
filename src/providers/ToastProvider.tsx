import { Toaster, toast } from "sonner";

type ToastType = "success" | "error" | "info" | "warning";

interface ShowToastOptions {
  message: string;
  type?: ToastType;
  duration?: number;
  description?: string;
}

export const showToast = ({ message, type = "info", duration = 3000, description }: ShowToastOptions) => {
  const toastConfig = {
    duration,
    description,
  };

  switch (type) {
    case "success":
      toast.success(message, toastConfig);
      break;
    case "error":
      toast.error(message, toastConfig);
      break;
    case "warning":
      toast.warning(message, toastConfig);
      break;
    case "info":
    default:
      toast.info(message, toastConfig);
  }
};

export const ToastProvider = () => {
  return (
    <>
      <Toaster
        duration={3000}
        position='top-right'
        visibleToasts={4}
        gap={8}
        toastOptions={{
          unstyled: true,
          classNames: {
            toast:
              "w-full max-w-[360px] flex items-start gap-2.5 px-3.5 py-2.5 rounded-xl bg-surface/95 backdrop-blur-md border border-surface-border text-text-primary shadow-xl shadow-black/25 relative overflow-hidden select-none",
            icon: "shrink-0 mt-0.5",
            content: "min-w-0 flex-1",
            title: "text-xs font-semibold text-text-primary truncate leading-snug",
            description: "text-[11px] text-text-secondary line-clamp-2 break-words mt-0.5 leading-relaxed",
            actionButton:
              "px-2.5 py-1 rounded-lg font-medium text-[11px] bg-surface-subtle hover:bg-surface-hover border border-surface-border text-text-primary transition-colors shrink-0",
            cancelButton:
              "px-2.5 py-1 rounded-lg font-medium text-[11px] bg-transparent hover:bg-surface-hover text-text-secondary transition-colors shrink-0",
            closeButton:
              "bg-surface-subtle hover:bg-surface-hover border border-surface-border text-text-muted hover:text-text-primary rounded-md transition-colors",
            success: "border-success/30 [&_[data-icon]]:text-success",
            error: "border-danger/30 [&_[data-icon]]:text-danger",
            warning: "border-warning/30 [&_[data-icon]]:text-warning",
            info: "border-accent/30 [&_[data-icon]]:text-accent",
          },
        }}
      />

      <style
        dangerouslySetInnerHTML={{
          __html: `
        [data-sonner-toast] {
          position: relative;
        }

        [data-sonner-toast]::after {
          content: "";
          position: absolute;
          bottom: 0;
          left: 0;
          right: 0;
          height: 2px;
          background: var(--accent-color, #38bdf8);
          opacity: 0.75;
          transform-origin: left;
          animation: toast-progress var(--duration, 3000ms) linear forwards;
        }

        [data-sonner-toast][data-type="success"]::after {
          background: var(--success-color, #10b981);
        }

        [data-sonner-toast][data-type="error"]::after {
          background: var(--danger-color, #f43f5e);
        }

        [data-sonner-toast][data-type="warning"]::after {
          background: var(--warning-color, #f59e0b);
        }

        [data-sonner-toast][data-type="info"]::after {
          background: var(--accent-color, #38bdf8);
        }

        @keyframes toast-progress {
          from {
            transform: scaleX(1);
          }
          to {
            transform: scaleX(0);
          }
        }

        [data-sonner-toast]:hover::after {
          animation-play-state: paused;
        }
      `,
        }}
      />
    </>
  );
};
