require 'xcodeproj'
require 'fileutils'
require 'rexml/document'
project = Xcodeproj::Project.open('HelloWorld.xcodeproj')
app = project.targets.find { |target| target.name == 'HelloWorld' }
# Configure only the generated simulator app. Its private Keychain group must
# remain stable across both XCTest launches and backend credential rotation.
entitlements = 'FastgenticSimulator.entitlements'
application_id = 'FGTEST0001.$(PRODUCT_BUNDLE_IDENTIFIER)'
Xcodeproj::Plist.write_to_path({
  'application-identifier' => application_id,
  'keychain-access-groups' => [application_id]
}, entitlements)
app.build_configurations.each do |config|
  config.build_settings['CODE_SIGN_ENTITLEMENTS[sdk=iphonesimulator*]'] = entitlements
end
test = project.new_target(:ui_test_bundle, 'SignedSession', :ios, '16.0')
test.add_dependency(app)
test.build_configurations.each do |config|
  config.build_settings.merge!(
    'PRODUCT_NAME' => test.name,
    'PRODUCT_BUNDLE_IDENTIFIER' => 'org.fastgentic.qualification.uitests',
    'GENERATE_INFOPLIST_FILE' => 'YES', 'SWIFT_VERSION' => '5.0',
    'TEST_TARGET_NAME' => app.name, 'TARGETED_DEVICE_FAMILY' => '1,2'
  )
end
dir = 'SignedSession'
FileUtils.mkdir_p(dir)
FileUtils.cp(ARGV.fetch(0), "#{dir}/session.swift")
FileUtils.cp(ARGV.fetch(1), "#{dir}/session.txt")
FileUtils.cp(ARGV.fetch(2), "#{dir}/catalogue.txt")
group = project.main_group.new_group(dir, dir)
test.source_build_phase.add_file_reference(group.new_file('session.swift'))
test.resources_build_phase.add_file_reference(group.new_file('session.txt'))
test.resources_build_phase.add_file_reference(group.new_file('catalogue.txt'))
project.save
scheme = Xcodeproj::XCScheme.new
scheme.add_build_target(app)
scheme.add_test_target(test)
scheme.set_launch_target(app)
scheme.save_as(project.path, 'SignedSession', true)
