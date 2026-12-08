# Troubleshooting

| Symptom | Check |
| --- | --- |
| Destination already exists | Choose an unused project directory. The generator protects existing projects. |
| Missing native template or digest mismatch | Use the exact package and version in the starter instructions and keep the original npm tarball. |
| Loopback connection refused on Android | Start the fixture and run adb reverse tcp:49414 tcp:49414 for the selected development device. |
| Authentication rejected | Use the token created by the running fixture. Each fresh fixture has its own token. |
| Streaming transport unavailable | Check the response Content-Type and whether fetch exposes a readable response body. |
| Request rejected while another invocation is active | The fixture permits one invocation at a time. Check the first request's outcome before submitting another action. |

[Starter setup](getting-started.md)
