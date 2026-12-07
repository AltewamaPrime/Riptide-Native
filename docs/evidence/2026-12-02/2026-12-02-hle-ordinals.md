command: python tools/pe_exports.py C:\Windows\System32\ws2_32.dll 111 115 151 1 2 3 4 52 57 6 7 9 11 10 13 16 17 18 19 20 21 22 23 ; python tools/pe_exports.py C:\Windows\System32\GameInput.dll 1 2 3
date: 2026-12-02
host: DESKTOP-BIA77HV, Windows Microsoft Windows NT 10.0.26200.0, Python 3.13.15
result: the local ws2_32.dll export table maps all 23 imported ordinals to names, and GameInput.dll #1 is GameInputCreate. These are the local build's names; the loader reads the loaded module's export table at run time and never hardcodes the table.

```text
== ws2_32.dll ==
file: C:\Windows\System32\ws2_32.dll
name: WS2_32.dll
ordinal_base: 1 functions: 500 names: 196
timestamp: 0x6707829b
sha256: d4dbce9799d1b6260b20c595f212496a0d3067428a0b5a1a9a33d325f6ca1a4b
  #111 -> WSAGetLastError
  #115 -> WSAStartup
  #151 -> __WSAFDIsSet
  #1 -> accept
  #2 -> bind
  #3 -> closesocket
  #4 -> connect
  #52 -> gethostbyname
  #57 -> gethostname
  #6 -> getsockname
  #7 -> getsockopt
  #9 -> htons
  #11 -> inet_addr
  #10 -> ioctlsocket
  #13 -> listen
  #16 -> recv
  #17 -> recvfrom
  #18 -> select
  #19 -> send
  #20 -> sendto
  #21 -> setsockopt
  #22 -> shutdown
  #23 -> socket
exported: 196

== GameInput.dll ==
file: C:\Windows\System32\GameInput.dll
name: GameInput.dll
ordinal_base: 1 functions: 3 names: 3
timestamp: 0x17a67ad
sha256: 28e72f14b45113f1c6e93116dd111c4bf48d02bb29cacc1c9654070373d5d2b5
  #1 -> GameInputCreate
  #2 -> DllCanUnloadNow
  #3 -> DllGetClassObject
exported: 3
```

== use ==
- The table above is evidence for this Windows build, not a source of truth. The loader resolves an ordinal from the loaded module's export directory at run time; if the name is missing or the export does not exist, the bind fails and is listed.
- The translator's net.rs has hardcoded aliases (#2 bind, #4 connect, #20 sendto, #51 gethostbyaddr, #52 gethostbyname, #102/#103 WSAAsync...). Those are reference only; our runtime checks the local table and routes by the name it finds.
- GameInput.dll #1 is GameInputCreate. The translator implements it in gameinput.rs (not a stub); our runtime will implement it too.
