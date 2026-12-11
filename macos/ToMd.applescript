-- Droplet: i documenti trascinati sull'icona vengono passati a tomd.

on open droppedItems
	-- LibreOffice ha bisogno di una localizzazione UTF-8 per i nomi accentati.
	set command to "LC_ALL=en_US.UTF-8 " & quoted form of POSIX path of (path to resource "tomd")
	repeat with droppedItem in droppedItems
		set command to command & " " & quoted form of POSIX path of droppedItem
	end repeat
	
	try
		with timeout of 3600 seconds
			do shell script command & " 2>&1"
		end timeout
		if (count of droppedItems) is 1 then
			display notification "Creato src.md" with title "ToMd"
		else
			display notification ((count of droppedItems) as text) & " documenti convertiti" with title "ToMd"
		end if
	on error errorMessage
		activate
		display alert "Conversione non riuscita" message errorMessage as critical
	end try
end open

-- Con un doppio clic sull'app si scelgono i file da una finestra.
on run
	set chosen to choose file with prompt "Scegli i documenti da convertire" of type {"doc", "docx", "rtf", "odt"} with multiple selections allowed
	open chosen
end run
