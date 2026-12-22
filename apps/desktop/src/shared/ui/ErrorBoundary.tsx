import { Component, type ReactNode } from "react";
import { AlertTriangle, RotateCcw } from "lucide-react";
import { Button } from "./Button";

interface ErrorBoundaryProps {
  children: ReactNode;
}

interface ErrorBoundaryState {
  hasError: boolean;
  errorMessage: string;
}

export class ErrorBoundary extends Component<
  ErrorBoundaryProps,
  ErrorBoundaryState
> {
  constructor(props: ErrorBoundaryProps) {
    super(props);
    this.state = { hasError: false, errorMessage: "" };
  }

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return {
      hasError: true,
      errorMessage: error?.message || "Unexpected UI error",
    };
  }

  componentDidCatch(): void {
    // Handled via local recovery state; never leak user payloads externally.
  }

  handleRecover = () => {
    this.setState({ hasError: false, errorMessage: "" });
  };

  render() {
    if (this.state.hasError) {
      return (
        <div
          className="v2-theme v2-black-base flex h-screen w-screen items-center justify-center p-6 text-foreground"
          data-testid="global-error-boundary"
        >
          <div className="v2-card flex max-w-md flex-col items-center gap-4 rounded-2xl p-6 text-center">
            <div className="flex h-12 w-12 items-center justify-center rounded-xl border border-warn/35 bg-warn/10 text-warn">
              <AlertTriangle className="h-6 w-6" aria-hidden="true" />
            </div>
            <h2 className="text-base font-semibold">
              تم رصد خطأ غير متوقع / Unexpected Error Caught
            </h2>
            <p className="text-xs text-muted-foreground">
              {this.state.errorMessage}
            </p>
            <Button
              variant="primary"
              onClick={this.handleRecover}
              leftIcon={<RotateCcw className="h-4 w-4" aria-hidden="true" />}
            >
              إعادة المحاولة / Recover
            </Button>
          </div>
        </div>
      );
    }

    return this.props.children;
  }
}
