Pod::Spec.new do |s|
  s.name           = 'TunnelAudio'
  s.version        = '0.1.0'
  s.summary        = 'Receives PC audio over UDP and plays it with minimal delay'
  s.description    = s.summary
  s.license        = 'UNLICENSED'
  s.author         = 'Audio Tunnel'
  s.homepage       = 'https://docs.expo.dev/modules/'
  s.platforms      = { :ios => '16.4' }
  s.swift_version  = '5.9'
  s.source         = { git: '' }
  s.static_framework = true

  s.dependency 'ExpoModulesCore'
  s.frameworks = 'AVFoundation'

  s.source_files = '**/*.{h,cpp,swift}'
  # Plain C, so Swift can call it.
  s.public_header_files = 'core/TunnelCore.h'
  s.pod_target_xcconfig = {
    'DEFINES_MODULE' => 'YES',
    'SWIFT_COMPILATION_MODE' => 'wholemodule',
    'CLANG_CXX_LANGUAGE_STANDARD' => 'c++20',
    # Unoptimized audio code is too slow for small buffers.
    'GCC_OPTIMIZATION_LEVEL' => '3'
  }
end
