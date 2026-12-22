[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio ರನ್‌ಟೈಮ್‌ನ ವಿದೋಸ್ ಬ್ಯಾಕೆಂಡ್, MSVC ಟೂಲ್‌ಚೇನ್ ಅನ್ನು ದೃಷ್ಟಿಹೊಂದಿದೆ; ಪೂರ್ಣ ಪೋರ್ಟ್ ಮತ್ತು ವಿದೋಸ್ 11 `IoRing` ಮೇಲೆ ನೇರವಾಗಿ ಕಾರ್ಯಗತಗೊಳಿಸಲಾಗಿದೆ, ಏಕ-ಕೋರ್ ರನ್ ಲೂಪ್‌ಗೆ ಪ್ರೊಸೆಸರ್ ಗುಂಪು ಟೋಪೋಲಜಿ, ಕ್ರಾಸ್-ತ್ರೆಡ್ ವೇಕ್‌ಅಪ್, TCP, UDP, Unix ಡೊಮೇನ್ ಸಾಕೆಟ್ ಮತ್ತು ಫೈಲ್ ಪ್ರಿಮಿಟೈವ್‌ಗಳನ್ನು ಒದಗಿಸುತ್ತದೆ.

ವಿದೋಸ್‌ನ ಪೂರ್ಣ ಪೋರ್ಟ್ ಘಟನೆ ಪ್ರಕಾರಗಳನ್ನು ಬೇರ್ಕೊಳ್ಳುವುದಿಲ್ಲ; ಒಮ್ಮೆಯ ಕಾಯುವಿಕೆಯಲ್ಲಿ ಒಂದೇ ಸಮಯಕ್ಕೆ ಹಲವು ಪೂರ್ಣತೆ ರೆಕಾರ್ಡ್‌ಗಳನ್ನು ಸಂಗ್ರಹಿಸಬಹುದು. `hio_win` ಪ್ರತಿ ಲೂಪ್‌ಗೆ ಸಮಾನಾಂತರತೆ 1 ಇರುವ ಖಾತೆ ಪೋರ್ಟ್‌ನ್ನು ಸೃಷ್ಟಿಸುತ್ತದೆ; ಸಬ್ಮಿಟ್, ಸಂಗ್ರಹ ಮತ್ತು ವೇಕ್‌ಅಪ್ ಎರಡೂ ಒಂದೇ ತ್ರೆಡ್‌ಗೆ ಸಂಚಲಿಸಲಾಗುತ್ತದೆ; ಲಾಜಿಕಲ್ ಪ್ರೊಸೆಸರ್ 64 ಕ್ಕಿಂತ ಹೆಚ್ಚಿದ್ದರೆ, ಅಫಿನಿಟಿ ಪ್ರೊಸೆಸರ್ ಗುಂಪಿನ ಪ್ರಕಾರ ಕೋಡ್ ಮಾಡಲಾಗುತ್ತದೆ. ಫೈಲ್ ವ್ಯವಸ್ಥೆಯು ವಿದೋಸ್ 11 ನಲ್ಲಿ `IoRing` ಪೂರ್ಣತೆ ಘಟನೆಗಳನ್ನು `NtAssociateWaitCompletionPacket` ಮೂಲಕ ಒಂದೇ ಪೋರ್ಟ್‌ಗೆ ಸೇರಿಸುತ್ತದೆ; ಹಳೆಯ ಕರ್ನಲ್ ಮತ್ತು ಬೆಂಬಲಿಸದ ಕಾರ್ಯಗಳು Overlapped ನತ್ತ ಹಿಂಜರಿತ.

## ಪ್ರಮುಖ ಲಕ್ಷಣಗಳು

- ಹಲವಾರು ಪ್ರೊಸೆಸರ್ ಗುಂಪುಗಳು: `WinTopo` `GetLogicalProcessorInformationEx` ಮೂಲಕ ಪ್ರೊಸೆಸರ್ ಕೋರ್, NUMA ನೋಡ್ ಮತ್ತು ಗುಂಪು ಅಫಿನಿಟಿಯನ್ನು ಓದುತ್ತದೆ, `GetProcessGroupAffinity` ಮೂಲಕ ಪ್ರೊಸೆಸ್‌ಗೆ ಲಭ್ಯವಿಲ್ಲದ ಪ್ರೊಸೆಸರ್‌ಗಳನ್ನು ಕ್ಷೇತ್ರೀಕರಿಸುತ್ತದೆ; CPU ಗುರುತು `ಗುಂಪು_ಸಂಖ್ಯೆ << 6 | ಗುಂಪಿನ_ಬಿಟ್` ಎಂದು ಕೋಡ್ ಮಾಡಲಾಗುತ್ತದೆ, ಸ್ಥಾನಗೀತೆಯ ಸಂದರ್ಭದಲ್ಲಿ `SetThreadGroupAffinity` ಕರೆಯಲಾಗುತ್ತದೆ.
- ಸೂನ್ಯ-ಅಲೋಕೇಶನ್ ಪೂರ್ಣತೆ ಸ್ಲಾಟ್: ಪ್ರತಿ ಆ-ಬೋರ್ಡ್ ಕಾರ್ಯವು 64 ಬೈಟ್, ಕ್ಯಾಶ್-ರೈನ್ ಇರಿಯುಟ್‌ನ ಒಂದು ಸ್ಲಾಟ್‌ನ್ನು ವ್ಯವಹರಿಸುತ್ತದೆ; ಮೊದಲ 32 ಬೈಟ್ ನಿಖರವಾಗಿ 64-ಬಿಟ್ `OVERLAPPED` ಅನ್ನು ವ್ಯಾಪಿಸುತ್ತದೆ, ಕರ್ನಲ್ ಮರಳಿಸುವ ಅದ್ರೆಸ್ ಸ್ಲಾಟ್ ಅದ್ರೆಸ್ ಆಗಿಯೇ ಇರುತ್ತದೆ; 4KB ಪೇಜ್-ಬೇಸ್ ಪೋರ್ಟ್ ಕ್ಯಾಶ್ ಅದ್ರೆಸ್‌ನನ್ನು ಸ್ಲಾಟ್‌ಗೆ ಪರಿವರ್ತಿಸುತ್ತದೆ, ಬಾಹ್ಯ ಅಥವಾ ಮಿತಿ-ಅತೀ ಅದ್ರೆಸ್‌ಗಳನ್ನು ನೇರವಾಗಿ ತ್ಯಜಿಸಲಾಗುತ್ತದೆ, ಡಿ-ರೆಫೆರೆನ್ಸ್ ಮಾಡುವುದಿಲ್ಲ. ಒಮ್ಮೆಯ `GetQueuedCompletionStatusEx` ಗರಿಷ್ಠ 256 ರೆಕಾರ್ಡ್‌ಗಳನ್ನು ಸಂಗ್ರಹಿಸುತ್ತದೆ.
- ಸಿಸ್ಟಮ್ ಕಾಲ್ ಇಲ್ಲದ ವೇಕ್‌ಅಪ್: `WinWake` ಚಾಲನೆ, ಅಧಿಕೃತ, ನಿಷ್ಕ್ರಿಯ ಎರಡೂ ಸ್ಥಿತಿಗಳ ಷೇರ್ಡ್ ಫ್ಲ್ಯಾಗ್ ಮೂಲಕ ಸಂದೇಶಾಚರಣೆ ಮತ್ತು ಗುರಿ ಲೂಪ್‌ನ ನಡುವೆ ಸಂಚಲಿಸುತ್ತದೆ; ಗುರಿ ಲೂಪ್ ಚಾಲನೆಯಲ್ಲಿ ಅಥವಾ ಅಲವಿಡ್ಯ ಘೋಷಣೆ ಇದ್ದರೆ ಕೇವಲ ಅಟಾಮಿಕ್ ಫ್ಲ್ಯಾಗ್‌ನನ್ನು ಬದಲಾಯಿಸಲಾಗುತ್ತದೆ, ಗುರಿ ನಿಷ್ಕ್ರಿಯಕ್ಕೆ ಹೋಗಿರುವಾಗ ಮಾತ್ರ `PostQueuedCompletionStatus` ಮೂಲಕ ವೇಕ್‌ಅಪ್ ರೆಕಾರ್ಡ್ ಬಿಡುಗಡೆ ಮಾಡಲಾಗುತ್ತದೆ.
- ಎಕ್ಸ್ಟೆನ್ಷನ್ ಪಾಯಿಂಟರ್ ದೇರ್-ರೆಸಲ್ಯೂಷನ್: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` ಎರಡೂ ಪ್ರತಿ ಲೂಪ್‌ನಲ್ಲಿ ಅದ್ರೆಸ್ ಫ್ಯಾಮಿಲಿ ಪ್ರಕಾರ ಒಂದೇ ಬಾರಿ ಪೀಚಾ ಮಾಡಿ ಫಲಿತಾಂಶಗಳನ್ನು ಕ್ಯಾಶ್ ಮಾಡಲಾಗುತ್ತದೆ, ವಾಸನೆಯೂ ಕ್ಯಾಶ್. ಆರಂಭಿಕ ಸಂದರ್ಭದಲ್ಲಿ `XP1_IFS_HANDLES` ಮೂಲಕ ಪ್ರತಿ ಅದ್ರೆಸ್ ಫ್ಯಾಮಿಲಿಯನ್ನು ಪೀಚಾ ಮಾಡಲಾಗುತ್ತದೆ, ಬೆಂಬಲಿತ ಆಗಿದ್ದರೆ `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ಮತ್ತು `FILE_SKIP_SET_EVENT_ON_HANDLE` ಹೊರಬಡೆಯಲಾಗುತ್ತದೆ, ಸಿಂಕ್‌ಕ್ರಿಫಿಕ್ ಪೂರ್ಣತೆ ಇವೆರಡೂ ರೆಕಾರ್ಡ್ ಬಿಡುಗಡೆ ಮಾಡುವುದಿಲ್ಲ.
- ಮ್ಯಾನೇಜ್ಡ್ ರಿಸಿವ್: `tcp_recv_managed` ಮೊದಲು ಶೂನ್ಯ-ಬೈಟ್ `WSARecv` ಮೂಲಕ ಓದಬಹುದಾದ ಕಾಯುತ್ತದೆ, ಬಫರ್ ಆಕ್ರಮಿಸುವುದಿಲ್ಲ; ನಂತರ `FIONREAD` ಮೂಲಕ ಓದಬಹುದಾದ ಬೈಟ್‌ಗಳ ಸಂಖ್ಯೆಯನ್ನು ಓದಿ, ಸೂಚನೆ ಪ್ರಕಾರ ಸಮೀಪದ ಸೈಸ್ ಕ್ಲಾಸ್‌ನ್ನು ಬಾಯ್ಳುತ್ತದೆ, ನಂತರ ಒಂದೇ ಸಮಯದಲ್ಲಿ ಓದುತ್ತದೆ.
- UDP ಸೆಗ್ಮೆಂಟೇಶನ್ ಮತ್ತು ಕೋಅಲೆಸ್: `UDP_SEND_MSG_SIZE` ಸೆಂಡ್-ಸೈಡ್ ಸೆಗ್ಮೆಂಟೇಶನ್ (USO) ಒದಗಿಸುತ್ತದೆ, ಒಮ್ಮೆ ಗರಿಷ್ಠ 512 ಸೆಗ್ಮೆಂಟ್, IPv4 ಪೇಲ್ಡ್ ಗರಿಷ್ಠ 65507 ಬೈಟ್, IPv6 65487 ಬೈಟ್; `UDP_RECV_MAX_COALESCED_SIZE` ರಿಸಿವ್-ಸೈಡ್ ಕೋಅಲೆಸ್ (URO) ಪ್ರಾರಂಭಿಸುತ್ತದೆ, `UDP_COALESCED_INFO` ಮತ್ತು ಟ್ರಾಫಿಕ್ ಕ್ಲಾಸ್‌ನನ್ನು `WSAMSG` ಕಂಟ್ರೋಲ್ ಬಫರ್‌ನಿಂದ ಗಡ್ಡೆ ಪರಿಶೀಲನೆ ಪರಿವರ್ತಿಸಲಾಗುತ್ತದೆ. ಸಾಕೆಟ್ ಅದೊಪ್ಪಿಕೊಂಡಾಗ `SIO_UDP_CONNRESET` ಮೂಲಕ ICMP ಪೋರ್ಟ್-ನಾನ್‌ರಿಚೆಬಲ್ ಎರರ್ ವರದಿಯನ್ನು ಮುಚ್ಚಲಾಗುತ್ತದೆ.
- Unix ಡೊಮೇನ್ ಸಾಕೆಟ್: ವಿದೋಸ್ 10 ನಿಂದ `AF_UNIX` ಸ್ಟ್ರೀಮಿಂಗ್ ಸಾಕೆಟ್, ಪಥ UTF-8 ನಲ್ಲಿ ಕೋಡ್ ಮಾಡಲಾಗಿದೆ NUL ಮುಗಿಸಲಾಗಿದೆ; ಕೂರ್ಲೆ ಪಥ, ಅಬ್ಸ್‌ಕ್ರಾಟ್ ನಾಂ, ಒಳಗಿನ NUL ಮತ್ತು ದೀರ್ಘ ಪಥ ತಿರಸ್ಕರಿಸಲಾಗುತ್ತದೆ; ಕ್ಲೈಂಟ್ ಸಂಪರ್ಕಿಸುವ ಮೊದಲು ಮೂರು-ಬೈಟ್ ಕೂರ್ಲೆ ಅದ್ರೆಸ್ ಬೈಂಡ್ ಮಾಡಲಾಗುತ್ತದೆ. `WSAEADDRINUSE` ಆದಾಗ ಕೇವಲ ರೀ-ರೆಸಲ್ಯೂಷನ್ ಪಾಯಿಂಟ್ ಆಗಿರುವ ಮತ್ತು ಪೀಚಾ ಕನೆಕ್ಷನ್ `WSAECONNREFUSED` ಮರಳಿಸುವ ಹಳೆಯ ಸಾಕೆಟ್ ಫೈಲ್‌ಗಳನ್ನು ತೆಗೆದುಹಾಕಲಾಗುತ್ತದೆ.
- ಫೈಲ್ ಮತ್ತು ಡೈರೆಕ್ಟರಿ ಪ್ರಿಮಿಟೈವ್‌ಗಳು: ವಿದೋಸ್ 11 `IoRing` ಲಾಕೇಶನ್ ರೀಡ್-ವೈಟ್ ಮತ್ತು ಫ್ಲಾಶ್ ಒದಗಿಸುತ್ತದೆ, ಅಪೆಂಡ್ ವೈಟ್, ಮೆಟಾಡಾಟಾ ಕಾರ್ಯಗಳು ಮತ್ತು ಹಳೆಯ ಕರ್ನಲ್ Overlapped ನಲ್ಲಿ ಹೋಗುತ್ತವೆ; ಓಪ್ನ ಸಮಯ ಮಿತಿ ಪಥ, ಲೆಂತ್ ಪರಿವರ್ತನೆ, ಡೈರೆಕ್ಟರಿ ಜನರೇಷನ್ ಇತ್ಯಾಧಿ ಬ್ಲಾಕಿಂಗ್ ಕರಿಯುಗಳನ್ನು ಮೊದಲ ಬಳಕೆಯಲ್ಲಿ ಪ್ರಾರಂಭವಾಗುವ ಏಕ-ತ್ರೆಡ್ `FsOffload` ಗೆ ಒಪ್ಪಿಸಲಾಗುತ್ತದೆ. `TransmitFile` ಫೈಲ್ ರೇಂಜ್‌ನನ್ನು ಸಾಕೆಟ್‌ಗೆ ಕಳುಹಿಸುತ್ತದೆ, ಒಮ್ಮೆ ಗರಿಷ್ಠ 0x7FFF_FFFE ಬೈಟ್.

## ಫೀಚರ್ ಗೇಟಿಂಗ್

| ಫೀಚರ್ ಪುದರ | ಸಂಪರ್ಕ ಪ್ರಾರಂಭ | ಹೊಸ ಸಾಮರ್ಥ್ಯಗಳು |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| ಮೂಲಭೂತ ಕೂರ್ಲೆ ಫೀಚರ್ | ಇಲ್ಲ | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | ಇಲ್ಲ | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` ಕಾರ್ಯಗತೀಕರಣ |
| `tcp` | `net` | `TcpDriver` ಕಾರ್ಯಗತೀಕರಣ, `AcceptEx`/`ConnectEx` ಸಂಪರ್ಕ, ವೆಕ್ಟರ್ ಸೆಂಡ್-ರಿಸಿವ್, ಮ್ಯಾನೇಜ್ಡ್ ಪ್ಯಾಕೆಟ್ ರಿಸಿವ್ |
| `udp` | `net` | `UdpDriver` ಕಾರ್ಯಗತೀಕರಣ, 64 ಪ್ಯಾಕೆಟ್ ಬ್ಯಾಚ್ ಸೆಂಡ್-ರಿಸಿವ್, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` ಕಾರ್ಯಗತೀಕರಣ, `AF_UNIX` ಪಥ ಕೋಡಿಂಗ್ ಮತ್ತು ಹಳೆಯ ಪಥ ಸ್ವೀಕರಣ |
| `fs` | ಇಲ್ಲ | `WinFile`, `IoRingSummary`, `FsDriver` ಕಾರ್ಯಗತೀಕರಣ, `IoRing` ಪೀಚಾ ಮತ್ತು `FsOffload` |
| `signal` | ಇಲ್ಲ | `WinSignal`, `SignalDriver` ಕಾರ್ಯಗತೀಕರಣ, `simulate_ctrl_event` |

`fs` ಮತ್ತು `tcp` ಇವೆರಡೂ ಒಟ್ಟಿಗೆ ಪ್ರಾರಂಭಿಸಿದಾಗ, `WinDriver` ಸೇರಿಸಿ `SendFileDriver` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ, `send_file_handle` ಮತ್ತು `send_file_raw` ಒದಗಿಸುತ್ತದೆ, `TransmitFile` ಮೂಲಕ ಫೈಲ್-ಸಾಕೆಟ್ ಟ್ರಾನ್ಸ್‌ಫರ್ ಪೂರ್ಣಗೊಳಿಸುತ್ತದೆ.

## ಫೈಲ್ ವ್ಯವಸ್ಥೆ

- `src/lib.rs`: ಮಾಡ್ಯೂಲ್ ಸಂಘಟನೆ, ಫೀಚರ್ ಗೇಟಿಂಗ್ ಮತ್ತು ಕ್ರೇಟ್ ಖಾತೆ ಪಬ್ಲಿಕ್ ಎಕ್ಸ್‌ಪೋರ್ಟ್.
- `src/error.rs`: `WinError` ಮತ್ತು `io::Error` ಗೆ ಪರಿವರ್ತನೆ.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, ಸ್ಲಾಟ್ ಟೇಬಲ್, ಪೇಜ್-ಬೇಸ್ ಪೋರ್ಟ್ ಕ್ಯಾಶ್ ಮತ್ತು ಪೂರ್ಣ ಪೋರ್ಟ್ ಸಂಗ್ರಹ.
- `src/topo.rs`: `WinTopo`, ಪ್ರೊಸೆಸರ್ ಗುಂಪು ಮತ್ತು NUMA ಪೀಚಾ, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: ಮೂರು-ಸ್ಥಿತಿ ವೇಕ್ ಫ್ಲ್ಯಾಗ್ ಮತ್ತು `PostQueuedCompletionStatus` ವೇಕ್‌ಅಪ್, `WinWake` ಕಾರ್ಯಗತೀಕರಣ.
- `src/ioring.rs`: `IoRing` ಡೈನಾಮಿಕ್ ಲೋಡ್, `IoRingBridge`, `IoRingSummary` ಮತ್ತು ವೇಟ್-ಕಂಪ್ಲೀಷನ್ ಪಾಕೆಟ್ ಸಂಬಂಧ.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock ಎಕ್ಸ್‌ಟೆನ್ಷನ್ ಕ್ಯಾಶ್ ಮತ್ತು ಅದ್ರೆಸ್ ಕೋಡಿಂಗ್.
- `src/tcp.rs`: `TcpDriver` ಕಾರ್ಯಗತೀಕರಣ, `AcceptEx`/`ConnectEx`, ವೆಕ್ಟರ್ ಸೆಂಡ್-ರಿಸಿವ್, ಮ್ಯಾನೇಜ್ಡ್ ಪ್ಯಾಕೆಟ್ ರಿಸಿವ್ ಮತ್ತು `TransmitFile`.
- `src/udp.rs`: `UdpDriver` ಕಾರ್ಯಗತೀಕರಣ, ಬ್ಯಾಚ್ ಸೆಂಡ್-ರಿಸಿವ್, USO/URO ಕಂಟ್ರೋಲ್ ಮೆಸೇಜ್ ಮತ್ತು ಪ್ಯಾಕೆಟ್-ಬೈ-ಪ್ಯಾಕೆಟ್ ಹಿಂಜರಿತ.
- `src/uds.rs`: `UdsDriver` ಕಾರ್ಯಗತೀಕರಣ, ಲೋಕಲ್ ಅದ್ರೆಸ್ ಕೋಡಿಂಗ್ ಮತ್ತು ಹಳೆಯ ಪಥ ಸ್ವೀಕರಣ.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ಮತ್ತು Overlapped ಫೈಲ್ ಪ್ರಿಮಿಟೈವ್‌ಗಳು.
- `src/signal.rs`: ಕನ್ಸೋಲ್ ಘಟನೆ ಅಬ್ಸ್ಕ್ರಿಬ್‌ಷನ್ ಮತ್ತು `WinSignal`.
- `examples/wake_cancel.rs`: ಕ್ರಾಸ್-ತ್ರೆಡ್ ವೇಕ್‌ಅಪ್, ಆಕ್ಸಿಲ್ಯರಿ ಡ್ರೇನ್, ಷ್ಟೇಜ್ಡ್ ಸಬ್ಮಿಟ್ ಮತ್ತು ನಿಷ್ಕ್ರಿಯ ಸ್ವೀಕರಣ ಪ್ರದರ್ಶನ.

## ಬಳಕೆ ಮತ್ತು ಇಂಟರ್ಫೇಸ್

ಕೆಳಗಿನ ಪೂರ್ಣ ಕಾರ್ಯಸಾಮರ್ಥ್ಯದ ಉದಾಹರಣೆ `examples/wake_cancel.rs` ಗೆ ಹೊಂದಿಕೊಳ್ಳುತ್ತದೆ:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### ಮೂಲಭೂತ ಡ್ರೈವರ್ ಮತ್ತು ಕ್ರಾಸ್-ತ್ರೆಡ್ ವೇಕ್‌ಅಪ್

- `WinPlatform` `Platform` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ, `probe_topo` `WinTopo` ಮರಳಿಸುತ್ತದೆ, `new_driver` ಪ್ರಸ್ತುತ ತ್ರೆಡ್‌ಗೆ ಬೈಂಡ್‌ಡ್ `Rc<WinDriver>` ಮತ್ತು ಕ್ರಾಸ್-ತ್ರೆಡ್ ಪರಿವರ್ತನೆ ಮಾಡಬಹುದಾದ `WinWake` ಸೃಷ್ಟಿಸುತ್ತದೆ; `WinDriver::new` ಸಮಾನ ರೀತಿ ಲಭ್ಯವಿದೆ.
- `WinDriver` `IoDriver` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ: `flush_submit` ಮೊದಲು ಆಕ್ಸಿಲ್ಯರಿ ಮೂಲಗಳು ಮತ್ತು ಸಿಗ್ನಾಲ್ ಡಿಲಿವರಿಯನ್ನು ಖಾಲಿ ಮಾಡುತ್ತದೆ, `fs` ಪ್ರಾರಂಭಿಸಿದಾಗ ರಿಂಗ್ ಕ್ಯೂ ಅನ್ನು ಫ್ಲಾಶ್ ಮಾಡುತ್ತದೆ; `submit_wait(None)` ಪೂರ್ಣತೆ, ವೇಕ್‌ಅಪ್ ಅಥವಾ ಸಿಗ್ನಾಲ್ ಕಾಯುತ್ತದೆ, `Some(d)` ಕಾಯುವಿಕೆ ಅವಧಿಯನ್ನು ಮಿತಿಪಡಿಸುತ್ತದೆ, ಶೂನ್ಯ ಅವಧಿ ಒಂದೇ ಬಾರಿ ಡಿ-ಬ್ಲಾಕಿಂಗ್ ಸಂಗ್ರಹ ಮಾಡುತ್ತದೆ; `reclaim_idle` ನಿಷ್ಕ್ರಿಯ ಸ್ಲಾಟ್ ಪೇಜ್, ಪೋರ್ಲನ್ ಪೇಲ್ಡ್ ಮತ್ತು ಮಿತಿ-ಅತೀ ಡೀಬ್ಲ್ ಹೂಕ್‌ಗಳನ್ನು ಸ್ವೀಕರಿಸುತ್ತದೆ; ಇತ್ಯಾಧಿ `has_dirty_reclaim`, `raw_poll_handle` ಮತ್ತು `local_wake` ಒದಗಿಸಲಾಗಿದೆ.
- `WinDriver` `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` ಮತ್ತು `nop_with_buf` ಒದಗಿಸುತ್ತದೆ; `net` ಪ್ರಾರಂಭಿಸಿದಾಗ `wsa_ext_query_cnt` ಒದಗಿಸಲಾಗುತ್ತದೆ.
- `AuxDrain::drain` ಈ ಸಮಯದ ಸಂಸ್ಕರಿಸಿದ ಏಂಟ್ರಿ ಸಂಖ್ಯೆಯನ್ನು ಮರಳಿಸುತ್ತದೆ. `submit_wait` ಕರ್ನಲ್‌ಗೆ ಪ್ರವೇಶಿಸುವ ಮೊದಲು ಮತ್ತು ಮರಳಿದ ನಂತರ ಒಮ್ಮೆ-ಒಮ್ಮೆ ರಿಜಿಸ್ಟರ್ಡ್ ಮೂಲಗಳನ್ನು ಖಾಲಿ ಮಾಡುತ್ತದೆ, ಆದ್ದರಿಂದ ಮೂಲ ತ್ರೆಡ್ ಇನ್‌ಪುಟ್ ಮಾಡಿದ ಏಂಟ್ರಿಗಳು ಟೈಮರ್ ಕಾಯಬೇಕಿಲ್ಲ, ಇತರ ತ್ರೆಡ್‌ಗಳಿಂದ ಇನ್‌ಪುಟ್ ಮಾಡಿದ ಏಂಟ್ರಿಗಳು ವೇಕ್‌ಅಪ್‌ನೊಂದಿಗೆ ಬರುತ್ತವೆ.
- `WinWake` `RemoteWake` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ, `wake` ಯಾವುದೇ ತ್ರೆಡ್‌ನಿಂದ ಕರೆಯಬಹುದು. ಹ್ಯಾಂಡಲ್ ಮುಚ್ಚಿದ ನಂತರ ಕರೆಯುವುದು ಅರ್ಥಹೀನ ಆಗುತ್ತದೆ; ಗುರಿ ಲೂಪ್ ಚಾಲನೆಯಲ್ಲಿ ಅಥವಾ ಅಲವಿಡ್ಯ ಘೋಷಣೆ ಇದ್ದರೆ ಕೇವಲ ಷೇರ್ಡ್ ಫ್ಲ್ಯಾಗ್ ಬದಲಿಸುತ್ತದೆ, ಗುರಿ ನಿಷ್ಕ್ರಿಯ ಆದಾಗ ಮಾತ್ರ ವೇಕ್‌ಅಪ್ ರೆಕಾರ್ಡ್ ಬಿಡುಗಡೆ ಮಾಡಲಾಗುತ್ತದೆ. `post_cnt` ಕರ್ನಲ್‌ಗೆ ನಿಜವಾಗಿ ಹೋದ ಡಿಲಿವರಿ ಸಂಖ್ಯೆಯನ್ನು ಲೆಕ್ಕಹಾಕುತ್ತದೆ.

### ಟೋಪೋಲಜಿ ಪೀಚಾ ಮತ್ತು ಕ್ಲಾಕ್

- `WinTopo` `Topology` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ, ಪ್ರೊಸೆಸರ್ ಕೋರ್, NUMA ನೋಡ್ ಮತ್ತು ಪ್ರೊಸೆಸರ್ ಗುಂಪುಗಳನ್ನು ಓದುತ್ತದೆ, ಪ್ರೊಸೆಸ್ ಲಭ್ಯವಿರುವ ಗುಂಪುಗಳಿಂದ ಕ್ಷೇತ್ರೀಕರಿಸಿ, ನೋಡ್, ಭೌತಿಕ ಕೋರ್, ಸಂಖ್ಯೆ ಪ್ರಕಾರ `allowed_cpu_li` ಅನ್ನು ಜೋಡಿಸುತ್ತದೆ. `pin_current` ಗುಂಪು ಅಫಿನಿಟಿ ಮೂಲಕ ಪ್ರಸ್ತುತ ತ್ರೆಡ್‌ನನ್ನು ಬೈಂಡ್ ಮಾಡುತ್ತದೆ, `pin_verify` ಗುಂಪು ಸಂಖ್ಯೆ ಮತ್ತು ಮಾಸ್ಕ್‌ನ್ನು ಪಠಿಸಿ ಪರಿಶೀಲಿಸುತ್ತದೆ.
- `WinClock` `Clock` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ, `now_ns` ಮತ್ತು `mono_now_ns` ಇವೆರಡೂ ಪರ್ಫಾರ್ಮನ್ಸ್ ಕೌಂಟರ್ ಓದುತ್ತವೆ; ಫ್ರೀಕ್ವೆನ್ಸಿ ಮೊದಲ ಪೀಚಾದಾಗ ಮಾತ್ರ ಓದಲಾಗುತ್ತದೆ ಮತ್ತು ಕ್ಯಾಶ್ ಮಾಡಲಾಗುತ್ತದೆ, ಪರಿವರ್ತನೆ 128-ಬಿಟ್ ಇಂಟರ್‌ಮೀಡಿಯಟ್ ಮೂಲಕ ಓವರ್ಫ್ಲೋ ತಡೆಯುತ್ತದೆ.
- `platform` ಮಾಡ್ಯೂಲ್ ವಿದೋಸ್ ಬಿಲ್ಡ್‌ನಲ್ಲಿ ಮಾತ್ರ ಇರುತ್ತದೆ, `IS_NATIVE` ಸದಾ ಸತ್ಯ.

### ಸಾಮಾನ್ಯ ಸಾಕೆಟ್ ಮತ್ತು ಬಫರ್

`net` ಫೀಚರ್ ಪ್ರಾರಂಭಿಸಬೇಕು.

- `UnboundSock` ಯಾವುದೇ ಲೂಪ್‌ಗೆ ಸೇರದ ಹ್ಯಾಂಡಲ್‌ನನ್ನು ಪ್ಯಾಕೆಟ್ ಮಾಡಿದೆ, `AsRawSocket` ಮತ್ತು `AsSocket` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ, `domain`, `sock_type` ಮೂಲಕ ಪ್ರೋಟೋಕಾಲ್ ಫ್ಯಾಮಿಲಿ ಮತ್ತು ಪ್ರಕಾರ ನೋಡಬಹುದು, ಕ್ರಾಸ್-ತ್ರೆಡ್ ಮೌಲ್ಯ-ಪರಿವರ್ತನೆ ಮಾಡಬಹುದು.
- `WinSock` ಲೂಪ್ ಅದೊಪ್ಪಿಕೊಂಡ ಸಾಕೆಟ್, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` ಮತ್ತು `is_bound` ಒದಗಿಸುತ್ತದೆ, `AsRawSocket` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ; `tcp` ಪ್ರಾರಂಭಿಸಿದಾಗ ಸೇರಿಸಿ `AsKtlsFd` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ. ಡಿಸ್ಟ್ರಕ್ಟರ್‌ನಲ್ಲಿ ಈ ಹ್ಯಾಂಡಲ್‌ನ ಎಲ್ಲ ಆ-ಬೋರ್ಡ್ ಕಾರ್ಯಗಳನ್ನು ರದ್ದು ಮಾಡಿ, ನಂತರ ಹ್ಯಾಂಡಲ್ ಮುಚ್ಚಲಾಗುತ್ತದೆ.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ಮತ್ತು `mapped_byte_cnt` ಒದಗಿಸುತ್ತದೆ; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` ಒದಗಿಸುತ್ತದೆ, `Deref<[u8]>` ಮತ್ತು `AsRef<[u8]>` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ.
- `WinDriver` `NetDriver` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ಮತ್ತು `sock_close` ಒದಗಿಸುತ್ತದೆ. ಎಲ್ಲಾ ಸಾಕೆಟ್‌ಗಳನ್ನು ಓವರ್‌ಲ್ಯಾಪ್, ನಾನ್-ಇನ್‌ಹೆರಿಟ್ ರೀತಿಯಲ್ಲಿ ಓಪನ್ ಮಾಡಿ ನಾನ್-ಬ್ಲಾಕಿಂಗ್‌ಗೆ ಹೊರಬಡೆಯಲಾಗುತ್ತದೆ; ಅದೊಪ್ಪಿಕೊಂಡಾಗ ಈ ಲೂಪ್‌ನ ಪೋರ್ಟ್‌ಗೆ ಬೈಂಡ್ ಮಾಡಲಾಗುತ್ತದೆ, `SockCfg` ಪ್ರಕಾರ ಅದ್ರೆಸ್ ರೀಯೂಸ್, `TCP_NODELAY`, ರಿಸಿವ್-ಸೆಂಡ್ ಬಫರ್ ಮತ್ತು `IPV6_V6ONLY` ಅನ್ವಯಿಸಲಾಗುತ್ತದೆ.

### TCP ಟ್ರಾನ್ಸ್‌ಫರ್

- `tcp` ಫೀಚರ್ ಪ್ರಾರಂಭಿಸಿದಾಗ, `WinDriver` `TcpDriver` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ಮತ್ತು `tcp_shutdown`.
- `tcp_accept_unbound` `AcceptEx` ಮೂಲಕ ರಿಸೀವ್ ಮಾಡುತ್ತದೆ, ಹೊಸ ಹ್ಯಾಂಡಲ್ ಪೋರ್ಟ್‌ನ ಹೊರಗಿನಲ್ಲಿ ಓಪನ್ ಆಗಿ, ಮೊದಲು ಇತರ ಕೋರ್‌ಗೆ ಪರಿವರ್ತಿಸಿ ಅದೊಪ್ಪಿಕೊಳ್ಳಬಹುದು; `tcp_connect` ಮತ್ತು `tcp_connect_with` `ConnectEx` ಮೂಲಕ ಸಂಪರ್ಕ ಮಾಡುತ್ತವೆ, ಮೊದಲ ಪ್ಯಾಕೆಟ್‌ನನ್ನು ಹ್ಯಾಂಶೇಕ್‌ನೊಂದಿಗೆ ಕಳುಹಿಸುತ್ತದೆ.
- ವೆಕ್ಟರ್ ಸೆಂಡ್-ರಿಸಿವ್ 16 ಇನ್‌ಲೈನ್ `WSABUF` ಮಿತಿಯಾಗಿರುತ್ತದೆ, ಮೀರಿದಾಗ ಹೀಪ್‌ಗೆ ವರ್ತಿಸಲಾಗುತ್ತದೆ; `tcp_send_zc` ಮತ್ತು `tcp_send` ಸಮಾನ, ಓವರ್‌ಲ್ಯಾಪ್ ಸೆಂಡ್ ಆಯ್ದೇ ಕಾಲಿಸರ್ ಬಫರ್‌ನನ್ನು ಪುನರ್ಉತ್ಪಾದಿಸುವುದಿಲ್ಲ.
- `tcp_recv_managed` ಶೂನ್ಯ-ಬೈಟ್ `WSARecv` ಮೂಲಕ ಓದಬಹುದಾದ ಕಾಯುತ್ತದೆ, `FIONREAD` ಓದಿದ ನಂತರ ಸೂಚನೆ ಪ್ರಕಾರ ಕನಿಷ್ಠ ಸೈಸ್ ಪೂಲ್ ಬ್ಲಾಕ್‌ನ್ನು ಬಾಯ್ಳುತ್ತದೆ; ಡಾಟಾ ಇತರ ಡೀರ್‌ಗೆ ಬಂದಾಗ ಪೂಲ್ ಬ್ಲಾಕ್ ಮರಳಿಸಿ ಮತ್ತೆ ಕಾಯುತ್ತದೆ.
- `fs` ಮತ್ತು `tcp` ಇವೆರಡೂ ಒಟ್ಟಿಗೆ ಪ್ರಾರಂಭಿಸಿದಾಗ, `WinDriver::send_file_handle` ಮತ್ತು `SendFileDriver::send_file_raw` `TransmitFile` ಮೂಲಕ ಚಾಂಕ್-ಬೈ-ಚಾಂಕ್ ಟ್ರಾನ್ಸ್‌ಫರ್ ಮಾಡುತ್ತವೆ, ಒಂದು ಚಾಂಕ್ ಗರಿಷ್ಠ 0x7FFF_FFFE ಬೈಟ್; ಫೈಲ್ ಮುಂಗಡ ಮುಗಿದಾಗ ಕಳುಹಿಸಿದ ಬೈಟ್‌ಗಳ ಸಂಖ್ಯೆಯನ್ನು ಮರಳಿಸುತ್ತದೆ.

### UDP ಬ್ಯಾಚ್ ಮತ್ತು ಸೆಗ್ಮೆಂಟೇಶನ್

`udp` ಫೀಚರ್ ಪ್ರಾರಂಭಿಸಬೇಕು.

- `WinDriver` `UdpDriver` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ, ಸಿಂಕ್ ಕನ್ಫಿಗ್ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ಅಸಿಂಕ್ ಏಕ-ಪ್ಯಾಕೆಟ್ ಮತ್ತು ಬ್ಯಾಚ್ ಸೆಂಡ್-ರಿಸಿವ್ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ಮತ್ತು ಡಿ-ಬ್ಲಾಕಿಂಗ್ ಫ್ಯಾಸ್ತ್‌ಪಾತ್ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ಒಳಗೊಂಡಿದೆ.
- ಒಂದು ಬ್ಯಾಚ್ ಗರಿಷ್ಠ 64 ಡೇಟಾಗ್ರಾಮ್, ಸೆಗ್ಮೆಂಟೆಡ್ ಸೆಂಡ್ ಗರಿಷ್ಠ 512 ಸೆಗ್ಮೆಂಟ್. `gso_max_seg` `UDP_SEND_MSG_SIZE` ಓದಿ ಪ್ರೋವೈಡರ್‌ಗೆ USO ಬೆಂಬಲ ಇದೆಯೇ ಎಂದು ಪೀಚಾ ಮಾಡುತ್ತದೆ, ಬೆಂಬಲಿತ ಆಗಿದ್ದರೆ ಪೂರ್ಣ ಪೇಲ್ಡ್ ಬಜೆಟ್ ಮರಳಿಸುತ್ತದೆ, ಇಲ್ಲದಿದ್ದರೆ 1; ಸೆಗ್ಮೆಂಟೇಶನ್ ಬೆಂಬಲಿಸದ ಅಥವಾ ಮಿತಿ ಮೀರಿದ ಎರರ್‌ಗಳನ್ನು ಪ್ಯಾಕೆಟ್-ಬೈ-ಪ್ಯಾಕೆಟ್ ಸೆಂಡ್‌ಗೆ ತಲೆಕೆಡಿಸಲಾಗುತ್ತದೆ.
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` ಮೂಲಕ ರಿಸಿವ್ ಕೋಅಲೆಸ್ ಪ್ರಾರಂಭಿಸುತ್ತದೆ; ಅಳವಡಿಸಲಾಗದ ಪ್ರೋವೈಡರ್‌ಗಳು ಈ ಕನ್ಫಿಗ್ ಅನ್ನು ನಿರ್ಲಿಪ್ತಗೊಳಿಸುತ್ತವೆ. ರಿಸಿವ್ ಮೆಸೇಜ್‌ನ ಕಂಟ್ರೋಲ್ ಬಫರ್‌ಗಳನ್ನು ಲೆಂತ್ ಮತ್ತು ಆಫ್‌ಸೆಟ್ ಪ್ರಕಾರ ಒಂದೊಂದಾಗಿ ಪರಿಶೀಲಿಸಲಾಗುತ್ತದೆ, ಕಡಿತ ಅಥವಾ ಹಾಳಾದಾಗ ಡೀ-ಕೋಡಿಂಗ್ ನಿಲ್ಲಿಸಲಾಗುತ್ತದೆ.
- `set_tos_ecn` IPv4 ಗೆ `IP_TOS`, IPv6 ಗೆ `IPV6_TCLASS` ಬರೆಯುತ್ತದೆ; ರಿಸೀವರ್‌ನು `IP_RECVTOS` ಅಥವಾ `IPV6_RECVTCLASS` ಸೇರಿಸಿದ ಟ್ರಾಫಿಕ್ ಕ್ಲಾಸ್‌ನ ಕನಿಷ್ಠ ಎರಡು ಬಿಟ್‌ಗಳನ್ನು ECN ಕೋಡ್‌ಪಾಯಿಂಟ್ ಆಗಿ ತೆಗೆದುಕೊಳ್ಳುತ್ತದೆ.
- ಡೇಟಾಗ್ರಾಮ್ ಸಾಕೆಟ್‌ಗಳನ್ನು ಅದೊಪ್ಪಿಕೊಂಡಾಗ `SIO_UDP_CONNRESET = FALSE` ಮೂಲಕ ICMP ಪೋರ್ಟ್-ನಾನ್‌ರಿಚೆಬಲ್ ಅನ್ನು ಇತರ ರಿಸಿವ್‌ಗಳಲ್ಲಿ `WSAECONNRESET` ಆಗಿ ತೋರುವುದನ್ನು ತಡೆಗಟ್ಟಲಾಗುತ್ತದೆ; ಒಟ್ಟಿಗೆ `IP_RECVTOS` ಪ್ರಾರಂಭಿಸಲಾಗುತ್ತದೆ, IPv6 ಗೆ ಸೇರಿಸಿ `IPV6_RECVTCLASS` ಮತ್ತು `IP_RECVTOS` ಪ್ರಾರಂಭಿಸಲಾಗುತ್ತದೆ.

### Unix ಡೊಮೇನ್ ಸಾಕೆಟ್

`uds` ಫೀಚರ್ ಪ್ರಾರಂಭಿಸಬೇಕು.

- `WinDriver` `UdsDriver` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ಮತ್ತು `uds_shutdown` ಒದಗಿಸುತ್ತದೆ.
- ಪಥ UTF-8 ನಲ್ಲಿ ಕೋಡ್ ಮಾಡಲಾಗಬಹುದಾದ ಫೈಲ್‌ಸಿಸ್ಟಮ್ ಪಥವಾಗಿರಬೇಕು; ಕೂರ್ಲೆ ಪಥ, ಮೊದಲ ಬೈಟ್ NUL ಆಗಿರುವ ಅಬ್ಸ್‌ಕ್ರಾಟ್ ನಾಂ, ಒಳಗಿನ NUL, ಮತ್ತು ಅಂತ್ಯ NUL ಜೊತೆ `sun_path` ನಲ್ಲಿ ಹೊರಬಡೆಯದ ಪದ್ದತಿ ಇತ್ಯಾಧಿ ತಿರಸ್ಕರಿಸಲಾಗುತ್ತದೆ.
- ವಿದೋಸ್ `ConnectEx` ನ ಗುರಿ ಸಾಕೆಟ್‌ಗೆ ಮೊದಲು ಲೋಕಲ್ ಅದ್ರೆಸ್ ಇರಬೇಕು, ಆದ್ದರಿಂದ ಕ್ಲೈಂಟ್ ಮೊದಲು ಮೂರು-ಬೈಟ್ ಕೂರ್ಲೆ ಅದ್ರೆಸ್ ಬೈಂಡ್ ಮಾಡುತ್ತದೆ; `AcceptEx` ಪ್ರತಿ ರಿಸಿವ್‌ನಲ್ಲಿ ಎರಡೂ ಕಡೆಯ ಪೂರ್ಣ ಅದ್ರೆಸ್ ಸಂಗ್ರಹ ಮತ್ತು ದಸ್ತಾವೇಜು ಬೇಡುವ ಲೀವೇಜ್‌ನನ್ನು ಸರ್ವೋದೈರಿಸುತ್ತದೆ.
- `uds_bind` `WSAEADDRINUSE` ಪರೀಕ್ಷಿಸುವಾಗ ಈ ಏಂಟ್ರಿಯನ್ನು ಪರಿಶೀಲಿಸುತ್ತದೆ: ಕೇವಲ ರೀ-ರೆಸಲ್ಯೂಷನ್ ಪಾಯಿಂಟ್ ಆಗಿರುವ ಮತ್ತು ಪೀಚಾ ಕನೆಕ್ಷನ್ `WSAECONNREFUSED` ಮರಳಿಸುವ ಸಾಕೆಟ್ ಫೈಲ್‌ಗಳನ್ನು ತೆಗೆದುಹಾಕಿ ಮತ್ತೆ ಪ್ರಯತ್ನಿಸಲಾಗುತ್ತದೆ; ಚಾಲರಾತ್ರಿ ಲಿಸ್ಟ್ನರ್, ಸಾಮಾನ್ಯ ಫೈಲ್, ಡೈರೆಕ್ಟರಿ ಮತ್ತು ಸಿಂಕ್‌ಲಿಂಕ್‌ಗಳನ್ನು ಸ್ವೀಕರಿಸಬಿಡುತ್ತದೆ.

### ಫೈಲ್ ಕಾರ್ಯಗಳು ಮತ್ತು ಸೂನ್ಯ-ಕಾಪಿ ಸೆಂಡ್

`fs` ಫೀಚರ್ ಪ್ರಾರಂಭಿಸಬೇಕು.

- `WinFile` `AsRawHandle` ಮತ್ತು `Debug` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ. ಹ್ಯಾಂಡಲ್ `Rc<OwnedHandle>` ನಲ್ಲಿ ಉಳಿಸಲಾಗಿದೆ, ಪ್ರತಿ ಆ-ಬೋರ್ಡ್ ಕಾರ್ಯವು ತನ್ನದೇ ಕ್ಲೋನ್‌ನ್ನು ಹೊಂದಿರುತ್ತದೆ, ಕ್ಯಾನ್ಸಲ್ future ಮತ್ತು ಮೌಲ್ಯ ತ್ಯಜಿಸಿದ ನಂತರೂ ಕೊನೆಯ ಹೊಂದಾಡುಗಾರ ಹ್ಯಾಂಡಲ್ ಮುಚ್ಚುತ್ತದೆ.
- `WinDriver` `FsDriver` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ಮತ್ತು `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` ಮತ್ತು `file_write_at` ಲಭ್ಯವಿದ್ದಾಗ `IoRing` ಗೆ ಸಬ್ಮಿಟ್ ಮಾಡಲಾಗುತ್ತದೆ, ಅಪೆಂಡ್ ವೈಟ್ ಮತ್ತು ಬೆಂಬಲಿಸದ ಫೈಲ್ ಹ್ಯಾಂಡಲ್‌ಗಳು Overlapped ನಲ್ಲಿ ಹೋಗುತ್ತವೆ; `file_sync` ಮೊದಲು ರಿಂಗ್ ಫ್ಲಾಶ್ ಪ್ರಯತ್ನಿಸುತ್ತದೆ, ವಿಫಲವಾದಾಗ `FsOffload` ಗೆ ಒಪ್ಪಿಸುತ್ತದೆ; `file_set_len` ಮತ್ತು `file_alloc` `SetFileInformationByHandle` ನ `FileEndOfFileInfo` ಮತ್ತು `FileAllocationInfo` ಮೂಲಕ ಪೂರ್ಣಗೊಳಿಸುತ್ತವೆ, ಪಶ್ಚಿಮವು ಕೇವಲ ಸರ್ವೋದೈರಿತವಾಗಿಸುತ್ತದೆ ಕಡಿಮೆ ಮಾಡುವುದಿಲ್ಲ; `file_advise` ಡಾಟಾ ಬದಲಾಯಿಸುವುದಿಲ್ಲ, ನೇರವಾಗಿ ಯಶಸ್ಸು ಮರಳಿಸುತ್ತದೆ.
- `overlapped_read_at` ಮತ್ತು `overlapped_write_at` ಪೂರ್ಣ ಪೋರ್ಟ್ ಪಥವನ್ನು ಕಡ್ಡಾಯ ಮಾಡುತ್ತವೆ, ರಿಂಗ್ ಬೆಂಬಲಿಸುವ ಕರ್ನಲ್‌ನಲ್ಲಿ ಹಿಂಜರಿತ ಶಾಖೆಗಳನ್ನು ಪರಿಶೀಲಿಸಲು ಸುಲಭ. `fs_offload_pending_cnt` ಮತ್ತು `fs_offload_orphan_cnt` ಅಪೂರ್ಣ ಮತ್ತು ರದ್ದು ಆದರೂ ಸಂಗ್ರಹಿಸದ ಕಾರ್ಯಗಳನ್ನು ವೀಕ್ಷಿಸುತ್ತವೆ.
- `FsOffload` ಮೊದಲ ಬ್ಲಾಕಿಂಗ್ ಫೈಲ್ ಕರಿಯಲ್ಲಿ ಪ್ರಾರಂಭವಾಗುತ್ತದೆ, ಏಕ-ತ್ರೆಡ್ ಆಗಿ ಓಪನ್, ಸಿಂಕ್, ಲೆಂತ್ ಪರಿವರ್ತನೆ, ಪ್ರೀ-ಅಲೋಕೇಶನ್, ಮೆಟಾಡಾಟಾ ಮತ್ತು ಡೈರೆಕ್ಟರಿ ಕಾರ್ಯಗಳನ್ನು ಚಲಿಸುತ್ತದೆ; ಕಾರ್ಯಗಳು ಚ್ಯಾನೆಲ್ ಮೂಲಕ ತಲುಪುತ್ತವೆ, ಪೂರ್ಣ ಫಲಿತಾಂಶ ಮತ್ತು ಒಂದು ವೇಕ್‌ಅಪ್ ಲೂಪ್‌ಗೆ ಮರಳುತ್ತದೆ, ಲೂಪ್ ನಿಂತಾಗ ಮೊದಲು ಚ್ಯಾನೆಲ್ ಮುಚ್ಚಿ ನಂತರ ತ್ರೆಡ್ ಮುಗಿಸುವುದನ್ನು ಕಾಯಲಾಗುತ್ತದೆ.
- `ioring_info` `Option<IoRingSummary>` ಮರಳಿಸುತ್ತದೆ, ಅದರಲ್ಲಿ `version`, `sq_size`, `cq_size` ಮತ್ತು `can_read`, `can_write`, `can_flush`, `can_cancel` ಪ್ರಸ್ತುತ ರಿಂಗ್‌ನನ್ನು ವಿವರಿಸುತ್ತವೆ; `ioring_sentinel_cnt` ಮತ್ತು `ioring_cqe_cnt` ವೇಕ್‌ಅಪ್ ರೆಕಾರ್ಡ್‌ಗಳು ಮತ್ತು ಪೂರ್ಣತೆ ಪದಗಳನ್ನು ಲೆಕ್ಕಹಾಕುತ್ತವೆ. ರಿಂಗ್ ಲಭ್ಯವಿಲ್ಲದಾಗ ಎಲ್ಲಾ ಕಾರ್ಯಗಳು Overlapped ಹಿಂಜರಿತದಲ್ಲಿದ್ದವು.

### ಕನ್ಸೋಲ್ ಸಿಗ್ನಾಲ್

`signal` ಫೀಚರ್ ಪ್ರಾರಂಭಿಸಬೇಕು.

- `WinSignal` ಕನ್ಸೋಲ್ ಘಟನೆ ಅಬ್ಸ್ಕ್ರಿಬ್‌ಷನ್ ಹ್ಯಾಂಡಲ್, `WinDriver` `SignalDriver` ಕಾರ್ಯಗತೀಕರಿಸುತ್ತದೆ: `signal_supported` `SignalSet::SHUTDOWN` ಮರಳಿಸುತ್ತದೆ, ಇಂಟರ್‌ರ್ಪ್ಟ್, ಔಟ್, ಕ್ಲೋಸ್, ಲಾಗ್‌ಔಟ್ ಮತ್ತು ಟರ್ಮಿನೇಟ್ ಅನ್ನು ಹೊರಬಡೆಯುತ್ತದೆ (`CTRL_CLOSE_EVENT` `SignalKind::Close` ಗೆ ನಮೂಕಿಸಲಾಗಿದೆ, `SignalKind::Hangup` ಕೇವಲ Unix ನಿಂದ ಲಭ್ಯವಿದೆ, ಇಲ್ಲಿ ಅಪಬೆಂಬಲಿತ ಎಂದು ಮರಳಿಸಲಾಗುತ್ತದೆ); `signal_open` ಬೇಡಿಕೆ ಸೆಟ್‌ನನ್ನು ಪರಿಶೀಲಿಸುತ್ತದೆ, `signal_next` ಮುಂದಿನ ಡಿಲಿವರಿ ಕಾಯುತ್ತದೆ. ಹ್ಯಾಂಡಲ್ ಸೇರಿದ ಲೂಪ್‌ಗೆ ಕೇವಲ ಡೀಬ್ಲ್-ರೆಫರೆನ್ಸ್ ಮಾಡುತ್ತದೆ, ಲೂಪ್ ನಾಶವಾದ ನಂತರ ಕರಿಯುವುದು ಎರರ್ ಮರಳಿಸುತ್ತದೆ; ಇತರ ಲೂಪ್‌ನ ಡ್ರೈವರ್ ಮೂಲಕ ಈ ಹ್ಯಾಂಡಲ್ ಬಳಸುವುದನ್ನು ತಿರಸ್ಕರಿಸಲಾಗುತ್ತದೆ, `signal_close` ಆಯ್ಡೆಮ್‌ಪೊಲೆಂಟ್ ಆಗಿ ಅಬ್ಸ್ಕ್ರಿಬ್‌ಷನ್ ತೆಗೆಯುತ್ತದೆ. ಹೊಸ ಹ್ಯಾಂಡಲ್ ಓಪನ್ ಮಾಡುವ ಮೊದಲು ಹಳೆಯ ಡಿಲಿವರಿಗಳನ್ನು ಸಂಗ್ರಹಿಸಲಾಗುತ್ತದೆ, ಘಟನೆಗಳು ಅದರ ಮೇಲೆ ಪುನರ್ಘೋಷಿಸಲ್ಪಡುವುದಿಲ್ಲ.

### ವಿದೋಸ್-ಏನ್ ಕ್ರಾಸ್-ಬಿಲ್ಡ್

ವಿದೋಸ್-ಏನ್ ಟಾರ್ಗೆಟ್‌ಗಳಲ್ಲಿ ಡ್ರೈವರ್, ನೆಟ್‌ವರ್ಕ್, ಫೈಲ್ ಮತ್ತು ಸಿಗ್ನಾಲ್ ಮಾಡ್ಯೂಲ್‌ಗಳು ಕಂಪೈಲ್ ಆಗುವುದಿಲ್ಲ, ಕೇವಲ `WinError` ಮತ್ತು `From<WinError> for io::Error` ಎಕ್ಸ್‌ಪೋರ್ಟ್ ಆಗುತ್ತವೆ, `platform` ಮಾಡ್ಯೂಲ್ ಇರುವುದಿಲ್ಲ. ಮೇಲಿನ ವರ್ಕ್‌ಸ್ಪೇಸ್ ಲಿನ್ಯಕ್ಸ್, ಮ್ಯಾಕ್‌ಒಎಸ್ ಇತ್ಯಾಧಿ ಪರಿಸರಗಳಲ್ಲಿ ಕ್ರಾಸ್-ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಕಂಪೈಲ್ ಮತ್ತು ಪರಿಶೀಲನೆ ಪೂರ್ಣಗೊಳಿಸಬಹುದು.
