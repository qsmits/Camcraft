## #2238 - Reuse the script declarations that the Post window displays

The Post dialog and its Process page share a reading of the script's declared options and end-unit words. Running the script every time the page draws costs two JavaScript engine loads per frame. The actual hold and posting code still run independently and never read the display values as a verdict.

The key compares the script text itself. A file can change without changing its path, length or timestamp. Failure to read the script leaves no options or end-unit choice from the previous reading. The cost of this choice is reading the source for comparison. Removing that read would require tracking edits outside the application.
