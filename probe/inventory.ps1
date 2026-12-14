# Local inspection. Explicit fields only. Do not publish raw console output.
Get-CimInstance Win32_OperatingSystem | Select-Object Caption,BuildNumber
Get-CimInstance Win32_ComputerSystem | Select-Object Manufacturer,Model,TotalPhysicalMemory
Get-CimInstance Win32_BIOS | Select-Object SMBIOSBIOSVersion
Get-CimInstance Win32_Processor | Select-Object Name,NumberOfCores,NumberOfLogicalProcessors
Get-CimInstance Win32_PhysicalMemory | Select-Object ConfiguredClockSpeed,Capacity,SMBIOSMemoryType
Get-CimInstance Win32_PnPSignedDriver |
  Where-Object DeviceName -Match 'NPU Compute|NVIDIA GeForce|AMD Radeon|Realtek.*(WiFi|GbE)' |
  Select-Object DeviceName,DriverVersion
Get-CimInstance Win32_Service |
  Where-Object DisplayName -Match 'GIGABYTE|AMD PMF|NVIDIA FrameView' |
  Select-Object DisplayName,State
Get-CimInstance -Namespace root/wmi BatteryStatus |
  Select-Object PowerOnline,ChargeRate,DischargeRate,RemainingCapacity
Get-CimInstance -Namespace root/wmi BatteryFullChargedCapacity | Select-Object FullChargedCapacity
Get-CimInstance -Namespace root/wmi WmiMonitorConnectionParams | Select-Object Active,VideoOutputTechnology
Get-NetAdapter -Physical | Select-Object InterfaceDescription,Status,LinkSpeed
Get-PhysicalDisk | Select-Object FriendlyName,Size,BusType,HealthStatus,FirmwareVersion
Get-Partition -DriveLetter C,D | Select-Object DriveLetter,DiskNumber
Get-Disk | Select-Object FriendlyName,Number
Get-Volume -DriveLetter C,D | Select-Object DriveLetter,FileSystem,Size,SizeRemaining
Get-Counter -ListSet * |
  Where-Object CounterSetName -Match 'GPU|NPU|thermal|Power|Energy' |
  Select-Object CounterSetName
# Active scheme names can contain personal labels. Keep these local.
powercfg /getactivescheme
nvidia-smi --query-gpu=name,driver_version,temperature.gpu,power.draw,power.limit --format=csv
