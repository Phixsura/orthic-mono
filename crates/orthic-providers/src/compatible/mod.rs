//! OpenAI-compatible provider adapters.
//! For providers that implement OpenAI's API format.

mod adapter;
mod ollama;

pub use adapter::CompatibleAdapter;
pub use ollama::Ollama;

/// Define an OpenAI-compatible provider backed by `CompatibleAdapter`.
///
/// Cloud variant: generates `with_api_key(api_key)` constructor.
/// Local variant: generates `with_url(url)` constructor.
macro_rules! define_compatible_provider {
    // Cloud API provider with default base URL and API key
    (cloud $struct_name:ident, $provider_name:expr, $base_url:expr) => {
        pub struct $struct_name {
            inner: super::CompatibleAdapter,
        }

        impl $struct_name {
            pub fn new(cfg: $crate::traits::ProviderConfig) -> Self {
                Self {
                    inner: super::CompatibleAdapter::new(cfg),
                }
            }

            pub fn with_api_key(api_key: String) -> Self {
                Self::new($crate::traits::ProviderConfig {
                    name: $provider_name.into(),
                    base_url: $base_url.into(),
                    api_key: Some(api_key),
                    ..Default::default()
                })
            }
        }

        #[async_trait::async_trait]
        impl $crate::Provider for $struct_name {
            fn name(&self) -> &str {
                $provider_name
            }

            async fn chat(
                &self,
                req: &$crate::UniversalRequest,
            ) -> Result<$crate::UniversalResponse, $crate::ProviderError> {
                self.inner.chat(req).await
            }

            async fn chat_stream(
                &self,
                req: &$crate::UniversalRequest,
            ) -> Result<$crate::ChatStream, $crate::ProviderError> {
                self.inner.chat_stream(req).await
            }
        }
    };

    // Local inference provider with user-supplied URL
    (local $struct_name:ident, $provider_name:expr) => {
        pub struct $struct_name {
            inner: super::CompatibleAdapter,
        }

        impl $struct_name {
            pub fn new(cfg: $crate::traits::ProviderConfig) -> Self {
                Self {
                    inner: super::CompatibleAdapter::new(cfg),
                }
            }

            pub fn with_url(url: String) -> Self {
                Self::new($crate::traits::ProviderConfig {
                    name: $provider_name.into(),
                    base_url: url,
                    api_key: None,
                    ..Default::default()
                })
            }
        }

        #[async_trait::async_trait]
        impl $crate::Provider for $struct_name {
            fn name(&self) -> &str {
                $provider_name
            }

            async fn chat(
                &self,
                req: &$crate::UniversalRequest,
            ) -> Result<$crate::UniversalResponse, $crate::ProviderError> {
                self.inner.chat(req).await
            }

            async fn chat_stream(
                &self,
                req: &$crate::UniversalRequest,
            ) -> Result<$crate::ChatStream, $crate::ProviderError> {
                self.inner.chat_stream(req).await
            }
        }
    };
}

// Cloud API providers (OpenAI-compatible with API key)
mod deepseek {
    define_compatible_provider!(cloud DeepSeek, "deepseek", "https://api.deepseek.com/v1");
}
mod moonshot {
    define_compatible_provider!(cloud Moonshot, "moonshot", "https://api.moonshot.cn/v1");
}
mod qwen {
    define_compatible_provider!(cloud Qwen, "dashscope", "https://dashscope.aliyuncs.com/compatible-mode/v1");
}
mod zhipu {
    define_compatible_provider!(cloud Zhipu, "zhipu", "https://open.bigmodel.cn/api/paas/v4");
}

// Local inference providers (OpenAI-compatible with URL)
mod tgi {
    define_compatible_provider!(local Tgi, "tgi");
}
mod vllm {
    define_compatible_provider!(local Vllm, "vllm");
}

pub use deepseek::DeepSeek;
pub use moonshot::Moonshot;
pub use qwen::Qwen;
pub use tgi::Tgi;
pub use vllm::Vllm;
pub use zhipu::Zhipu;
