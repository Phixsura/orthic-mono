import { Component, type ReactNode } from 'react';
import { AlertCircle, RefreshCw } from 'lucide-react';
import i18n from '@/i18n';

interface Props {
  children: ReactNode;
  fullScreen?: boolean;
}

interface State {
  hasError: boolean;
  error: Error | null;
}

export class ErrorBoundary extends Component<Props, State> {
  constructor(props: Props) {
    super(props);
    this.state = { hasError: false, error: null };
  }

  static getDerivedStateFromError(error: Error): State {
    return { hasError: true, error };
  }

  handleReset = () => {
    this.setState({ hasError: false, error: null });
  };

  render() {
    if (this.state.hasError) {
      return (
        <div className={`flex ${this.props.fullScreen ? 'h-screen' : 'h-64'} flex-col items-center justify-center gap-4 text-center`}>
          <AlertCircle className="h-10 w-10 text-red-400" />
          <div>
            <h3 className="text-lg font-medium text-slate-900">
              {i18n.t('errorBoundary.title')}
            </h3>
            <p className="mt-1 text-sm text-slate-500">
              {this.state.error?.message || i18n.t('errorBoundary.defaultMessage')}
            </p>
          </div>
          <button
            onClick={this.handleReset}
            className="inline-flex items-center gap-2 rounded-lg bg-indigo-600 px-4 py-2 text-sm font-medium text-white hover:bg-indigo-700"
          >
            <RefreshCw className="h-4 w-4" />
            {i18n.t('common.tryAgain')}
          </button>
          <a
            href="/"
            className="text-sm text-slate-500 hover:text-indigo-600"
          >
            {i18n.t('errorBoundary.goHome')}
          </a>
        </div>
      );
    }

    return this.props.children;
  }
}
