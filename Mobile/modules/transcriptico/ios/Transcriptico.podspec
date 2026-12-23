Pod::Spec.new do |s|
  s.name           = 'Transcriptico'
  s.version        = '0.1.0'
  s.summary        = 'transcriptico on-device speech recognition'
  s.description    = 'TinyASR engine, microphone capture, and keyboard insertion for transcriptico'
  s.author         = '98tools'
  s.homepage       = 'https://github.com/98tools/transcriptico'
  s.license        = { :type => 'GPL-3.0-or-later' }
  s.platforms      = { :ios => '16.4' }
  s.source         = { git: '' }
  s.static_framework = true

  s.dependency 'ExpoModulesCore'

  s.pod_target_xcconfig = {
    'DEFINES_MODULE' => 'YES',
    'SWIFT_OBJC_BRIDGING_HEADER' => '$(PODS_TARGET_SRCROOT)/Transcriptico-Bridging-Header.h',
    'OTHER_LDFLAGS' => '-ltranscriptico_engine -lc++',
    'LIBRARY_SEARCH_PATHS' => '$(PODS_TARGET_SRCROOT)',
  }

  s.source_files = "**/*.{h,m,mm,swift,hpp,cpp}"
  s.vendored_libraries = 'libtranscriptico_engine.a'
end
